#![forbid(unsafe_code)]

use crate::abi_signatures::Entry;
use crate::error::CodegenError;
use crate::lowering::Lowering;
use crate::runtime_calls::{RuntimeCall, call_runtime};
use crate::type_mapping::kind_code;
use cranelift_codegen::ir::{InstBuilder, Value, types};
use pseudolearn_aot_rt::{KIND_REFERENCE, effect_operation_cells};
use pseudolearn_ir::{Function, InstructionId, Operand, Operation, ValueId};
use std::collections::{HashMap, HashSet};

const EFFECT_FIRST_ARGUMENT: usize = 4;

pub(crate) fn transport_instructions(function: &Function) -> Vec<InstructionId> {
    let mut uses = Uses::default();
    for instruction in all_instructions(function) {
        let operation = function.columns.operation(instruction);
        for (position, operand) in function.columns.operands(instruction).iter().enumerate() {
            uses.record(operand, is_transport_use(operation, position));
        }
    }
    for block in &function.blocks {
        uses.rejected
            .extend(block.parameters.iter().map(|(value, _)| *value));
    }
    all_instructions(function)
        .filter(|instruction| {
            function.columns.operation(*instruction) == Some(Operation::CellLocal)
        })
        .filter(|instruction| {
            function
                .columns
                .result(*instruction)
                .is_some_and(|value| uses.only_transport(value))
        })
        .collect()
}

pub(crate) fn buffer_cell_values(function: &Function) -> HashSet<ValueId> {
    let mut analysis = BufferAnalysis::default();
    for (block_index, block) in function.blocks.iter().enumerate() {
        analysis
            .rejected
            .extend(block.parameters.iter().map(|(value, _)| *value));
        for (step, instruction) in block.instructions.iter().copied().enumerate() {
            analysis.visit(function, (block_index, step), instruction);
        }
    }
    analysis.eligible()
}

#[derive(Default)]
struct BufferAnalysis {
    definitions: HashMap<ValueId, (usize, usize, bool)>,
    writers: HashMap<ValueId, (usize, usize)>,
    loads: HashMap<ValueId, Vec<(usize, usize)>>,
    rejected: HashSet<ValueId>,
}

impl BufferAnalysis {
    fn visit(&mut self, function: &Function, site: (usize, usize), instruction: InstructionId) {
        let operation = function.columns.operation(instruction);
        let operands = function.columns.operands(instruction);
        match operation {
            Some(Operation::CellLocal) => {
                if let Some(result) = function.columns.result(instruction) {
                    self.definitions
                        .insert(result, (site.0, site.1, is_scalar_cell(operands)));
                }
            }
            Some(Operation::EffectCall) => self.visit_effect_call(site, operands),
            Some(Operation::CellLoadRaw) => self.visit_load_raw(site, operands),
            _ => self.reject_operands(operands),
        }
    }

    fn visit_effect_call(&mut self, site: (usize, usize), operands: &[Operand]) {
        let Some(first_cell) = effect_first_result_cell(operands) else {
            self.reject_operands(operands);
            return;
        };
        for (position, operand) in operands.iter().enumerate() {
            let Operand::Value(value) = operand else {
                self.reject_operand(operand);
                continue;
            };
            if position < first_cell || self.writers.insert(*value, site).is_some() {
                self.rejected.insert(*value);
            }
        }
    }

    fn visit_load_raw(&mut self, site: (usize, usize), operands: &[Operand]) {
        for (position, operand) in operands.iter().enumerate() {
            if position == 0
                && let Operand::Value(value) = operand
            {
                self.loads.entry(*value).or_default().push(site);
            } else {
                self.reject_operand(operand);
            }
        }
    }

    fn reject_operands(&mut self, operands: &[Operand]) {
        for operand in operands {
            self.reject_operand(operand);
        }
    }

    fn reject_operand(&mut self, operand: &Operand) {
        match operand {
            Operand::Value(value) => {
                self.rejected.insert(*value);
            }
            Operand::BlockTarget { arguments, .. } | Operand::FunctionTarget { arguments, .. } => {
                self.rejected.extend(arguments.iter().copied());
            }
            _ => {}
        }
    }

    fn eligible(&self) -> HashSet<ValueId> {
        let mut selected = HashSet::new();
        for (value, &(def_block, def_step, scalar)) in &self.definitions {
            if !scalar || self.rejected.contains(value) {
                continue;
            }
            let Some(&(write_block, write_step)) = self.writers.get(value) else {
                continue;
            };
            if write_block != def_block || write_step <= def_step {
                continue;
            }
            let same_block_after = self.loads.get(value).is_none_or(|reads| {
                reads.iter().all(|&(read_block, read_step)| {
                    read_block == write_block && read_step > write_step
                })
            });
            if same_block_after {
                selected.insert(*value);
            }
        }
        selected
    }
}

fn is_scalar_cell(operands: &[Operand]) -> bool {
    let Some(Operand::Type(stored)) = operands.first() else {
        return false;
    };
    kind_code(stored).is_some_and(|code| code != KIND_REFERENCE)
}

fn effect_first_result_cell(operands: &[Operand]) -> Option<usize> {
    let Some(Operand::Identifier(identity)) = operands.get(1) else {
        return None;
    };
    let (arguments, _) = effect_operation_cells(identity)?;
    EFFECT_FIRST_ARGUMENT.checked_add(arguments)
}

#[derive(Default)]
struct Uses {
    consumed: HashSet<ValueId>,
    rejected: HashSet<ValueId>,
}

impl Uses {
    fn record(&mut self, operand: &Operand, transport: bool) {
        match operand {
            Operand::Value(value) if transport => {
                self.consumed.insert(*value);
            }
            Operand::Value(value) => {
                self.rejected.insert(*value);
            }
            Operand::BlockTarget { arguments, .. } | Operand::FunctionTarget { arguments, .. } => {
                self.rejected.extend(arguments.iter().copied());
            }
            _ => {}
        }
    }

    fn only_transport(&self, value: ValueId) -> bool {
        self.consumed.contains(&value) && !self.rejected.contains(&value)
    }
}

fn is_transport_use(operation: Option<Operation>, position: usize) -> bool {
    match operation {
        Some(Operation::EffectCall) => position > 0,
        Some(Operation::CellLoadRaw) => position == 0,
        _ => false,
    }
}

fn all_instructions(function: &Function) -> impl Iterator<Item = InstructionId> + '_ {
    function
        .blocks
        .iter()
        .flat_map(|block| block.instructions.iter().copied())
}

pub(crate) fn hoist(lowering: &mut Lowering<'_, '_>) -> Result<(), CodegenError> {
    if lowering.variables.is_some() || lowering.cell_frame.is_none() {
        return Ok(());
    }
    for instruction in transport_instructions(lowering.function) {
        if lowering
            .function
            .columns
            .result(instruction)
            .is_some_and(|value| lowering.buffer_cells.contains(&value))
        {
            continue;
        }
        let cell = publish(lowering, instruction)?;
        lowering.transport_cells.insert(instruction, cell);
    }
    crate::result_cells::hoist(lowering)?;
    crate::loop_cells::hoist(lowering)?;
    Ok(())
}

fn publish(
    lowering: &mut Lowering<'_, '_>,
    instruction: InstructionId,
) -> Result<Value, CodegenError> {
    let Some(Operand::Type(stored)) = lowering.function.columns.operands(instruction).first()
    else {
        return Err(CodegenError::InvalidModule("cell.local without type"));
    };
    let kind = kind_code(stored).ok_or(CodegenError::InvalidModule("cell of unit"))?;
    let kind_value = lowering.builder.ins().iconst(types::I32, i64::from(kind));
    let word = call_runtime(
        lowering,
        &RuntimeCall {
            target: Entry::CellTransport,
            code_name: "uninitializedVariableRead",
            span: lowering.function.columns.span(instruction),
            operands: &[kind_value],
        },
    )?;
    Ok(lowering.builder.ins().ireduce(types::I32, word))
}
