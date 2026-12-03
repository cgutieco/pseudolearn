#![forbid(unsafe_code)]

use crate::abi_signatures::Entry;
use crate::error::CodegenError;
use crate::lowering::Lowering;
use crate::runtime_calls::{RuntimeCall, call_runtime};
use crate::type_mapping::kind_code;
use cranelift_codegen::ir::{InstBuilder, Value, types};
use pseudolearn_ir::{Function, InstructionId, Operand, Operation, ValueId};
use std::collections::HashSet;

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
    if lowering.function.suspendible
        || lowering.variables.is_some()
        || lowering.cell_frame.is_none()
    {
        return Ok(());
    }
    for instruction in transport_instructions(lowering.function) {
        let cell = publish(lowering, instruction)?;
        lowering.transport_cells.insert(instruction, cell);
    }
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
            target: Entry::CellLocal,
            code_name: "uninitializedVariableRead",
            span: lowering.function.columns.span(instruction),
            operands: &[kind_value],
        },
    )?;
    Ok(lowering.builder.ins().ireduce(types::I32, word))
}
