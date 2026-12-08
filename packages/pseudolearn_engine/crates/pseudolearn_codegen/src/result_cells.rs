#![forbid(unsafe_code)]

use crate::abi_signatures::Entry;
use crate::error::CodegenError;
use crate::lowering::Lowering;
use crate::runtime_calls::{RuntimeCall, call_runtime};
use crate::type_mapping::kind_code;
use cranelift_codegen::ir::{InstBuilder, types};
use pseudolearn_aot_rt::KIND_REFERENCE;
use pseudolearn_ir::{Function, InstructionId, Operand, Operation, ValueId};
use std::collections::HashSet;

pub(crate) fn result_instructions(function: &Function) -> Vec<InstructionId> {
    let mut uses = ResultUses::default();
    for instruction in all_instructions(function) {
        let operation = function.columns.operation(instruction);
        for (position, operand) in function.columns.operands(instruction).iter().enumerate() {
            uses.record(operation, position, operand);
        }
    }
    for block in &function.blocks {
        uses.rejected
            .extend(block.parameters.iter().map(|(value, _)| *value));
    }
    all_instructions(function)
        .filter(|instruction| {
            function.columns.operation(*instruction) == Some(Operation::CellLocal)
                && is_scalar_cell(function.columns.operands(*instruction))
        })
        .filter(|instruction| {
            function
                .columns
                .result(*instruction)
                .is_some_and(|value| uses.is_eligible(value))
        })
        .collect()
}

pub(crate) fn hoist(lowering: &mut Lowering<'_, '_>) -> Result<(), CodegenError> {
    for instruction in result_instructions(lowering.function) {
        if lowering.transport_cells.contains_key(&instruction)
            || lowering
                .function
                .columns
                .result(instruction)
                .is_some_and(|value| lowering.buffer_cells.contains(&value))
        {
            continue;
        }
        let cell = publish_scalar(lowering, instruction)?;
        lowering.transport_cells.insert(instruction, cell);
    }
    Ok(())
}

fn publish_scalar(
    lowering: &mut Lowering<'_, '_>,
    instruction: InstructionId,
) -> Result<cranelift_codegen::ir::Value, CodegenError> {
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

#[derive(Default)]
struct ResultUses {
    called: HashSet<ValueId>,
    loaded: HashSet<ValueId>,
    rejected: HashSet<ValueId>,
}

impl ResultUses {
    fn record(&mut self, operation: Option<Operation>, position: usize, operand: &Operand) {
        match operand {
            Operand::FunctionTarget { arguments, .. }
                if matches!(
                    operation,
                    Some(Operation::Call | Operation::CallVirtual | Operation::CallIndirect)
                ) =>
            {
                self.called.extend(arguments.iter().copied());
            }
            Operand::Value(value) if operation == Some(Operation::CellLoadRaw) && position == 0 => {
                self.loaded.insert(*value);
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

    fn is_eligible(&self, value: ValueId) -> bool {
        self.called.contains(&value)
            && self.loaded.contains(&value)
            && !self.rejected.contains(&value)
    }
}

fn is_scalar_cell(operands: &[Operand]) -> bool {
    let Some(Operand::Type(stored)) = operands.first() else {
        return false;
    };
    kind_code(stored).is_some_and(|code| code != KIND_REFERENCE)
}

fn all_instructions(function: &Function) -> impl Iterator<Item = InstructionId> + '_ {
    function
        .blocks
        .iter()
        .flat_map(|block| block.instructions.iter().copied())
}

#[cfg(test)]
#[path = "result_cells_tests.rs"]
mod tests;
