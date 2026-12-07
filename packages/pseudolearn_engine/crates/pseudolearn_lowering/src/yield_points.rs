use crate::yield_landing_kind::YieldLanding;
use pseudolearn_ir::columns::{InstructionDefinition, replace_operands};
use pseudolearn_ir::dominance::DominatorTree;
use pseudolearn_ir::{Block, BlockId, Function, InstructionId, IrSpan, Operand, Operation};
use std::collections::BTreeMap;

struct Bridge {
    identifier: BlockId,
    landing: Option<BlockId>,
    target: Operand,
    span: Option<IrSpan>,
}

struct Blocks {
    next: u32,
    stale_possible: bool,
    empty_landing: Option<BlockId>,
}

impl Blocks {
    fn fresh(&mut self) -> BlockId {
        self.next = self.next.saturating_add(1);
        BlockId(self.next)
    }
}

pub(crate) fn insert(function: &mut Function, landings: &BTreeMap<BlockId, YieldLanding>) {
    if !function.suspendible {
        return;
    }
    let dominance = DominatorTree::compute(function);
    let original = function.blocks.clone();
    let mut blocks = Blocks {
        next: original
            .iter()
            .map(|block| block.identifier.0)
            .max()
            .unwrap_or(0),
        stale_possible: stale_possible(function, landings),
        empty_landing: None,
    };
    for block in original {
        let landing = landings.get(&block.identifier).copied();
        rewrite(function, &dominance, (block, landing), &mut blocks);
    }
}

fn stale_possible(function: &Function, landings: &BTreeMap<BlockId, YieldLanding>) -> bool {
    let registers = landings
        .values()
        .any(|landing| !matches!(landing, YieldLanding::Empty));
    registers
        || function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .any(|instruction| {
                function.columns.operation(*instruction) == Some(Operation::TaskCancelPoint)
            })
}

fn push_block(function: &mut Function, identifier: BlockId, instructions: Vec<InstructionId>) {
    function.blocks.push(Block {
        identifier,
        parameters: Vec::new(),
        mass: 0,
        instructions,
    });
}

fn emit(
    function: &mut Function,
    (operation, operands): (Operation, &[Operand]),
    span: Option<IrSpan>,
) -> InstructionId {
    function.columns.push_instruction(
        InstructionDefinition {
            operation,
            result: None,
            span,
        },
        operands,
    )
}

fn landing_block(
    function: &mut Function,
    (landing, target, span): (Option<YieldLanding>, &Operand, Option<IrSpan>),
    blocks: &mut Blocks,
) -> Option<BlockId> {
    match landing? {
        YieldLanding::Cleanup(block) => Some(block),
        YieldLanding::InPlace => {
            let identifier = blocks.fresh();
            let jump = emit(
                function,
                (Operation::Jump, std::slice::from_ref(target)),
                span,
            );
            push_block(function, identifier, vec![jump]);
            Some(identifier)
        }
        YieldLanding::Empty if blocks.stale_possible => Some(empty_landing(function, blocks)),
        YieldLanding::Empty => None,
    }
}

fn empty_landing(function: &mut Function, blocks: &mut Blocks) -> BlockId {
    if let Some(existing) = blocks.empty_landing {
        return existing;
    }
    let identifier = blocks.fresh();
    let span = function.declaration_span;
    let returning = emit(function, (Operation::Return, &[]), span);
    push_block(function, identifier, vec![returning]);
    blocks.empty_landing = Some(identifier);
    identifier
}

fn append_bridge(function: &mut Function, bridge: &Bridge) {
    let mut instructions = Vec::new();
    if let Some(landing) = bridge.landing {
        let point = crate::suspension_points::target(landing);
        instructions.push(emit(
            function,
            (Operation::TaskCancelPoint, std::slice::from_ref(&point)),
            bridge.span,
        ));
    }
    instructions.push(emit(
        function,
        (Operation::TaskYieldCheck, &[]),
        bridge.span,
    ));
    let target = std::slice::from_ref(&bridge.target);
    instructions.push(emit(function, (Operation::Jump, target), bridge.span));
    push_block(function, bridge.identifier, instructions);
}

fn add_bridge(
    function: &mut Function,
    (target, landing, span): (Operand, Option<YieldLanding>, Option<IrSpan>),
    blocks: &mut Blocks,
) -> BlockId {
    let landing = landing_block(function, (landing, &target, span), blocks);
    let bridge = Bridge {
        identifier: blocks.fresh(),
        landing,
        target,
        span,
    };
    append_bridge(function, &bridge);
    bridge.identifier
}

fn rewrite(
    function: &mut Function,
    dominance: &DominatorTree,
    (block, landing): (Block, Option<YieldLanding>),
    blocks: &mut Blocks,
) {
    let Some(terminator) = block.instructions.last().copied() else {
        return;
    };
    let span = function
        .columns
        .span(terminator)
        .or(function.declaration_span);
    let mut operands = function.columns.operands(terminator).to_vec();
    for operand in &mut operands {
        let Operand::BlockTarget {
            target_block,
            arguments,
        } = operand
        else {
            continue;
        };
        if !dominance.dominates_block(*target_block, block.identifier) {
            continue;
        }
        let target = Operand::BlockTarget {
            target_block: *target_block,
            arguments: std::mem::take(arguments),
        };
        *target_block = add_bridge(function, (target, landing, span), blocks);
    }
    replace_operands(&mut function.columns, terminator, &operands);
}
