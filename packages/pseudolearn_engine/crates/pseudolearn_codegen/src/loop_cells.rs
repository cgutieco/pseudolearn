#![forbid(unsafe_code)]

use crate::abi_signatures::Entry;
use crate::error::CodegenError;
use crate::lowering::{Instruction, Lowering, bind_result};
use crate::runtime_calls::{RuntimeCall, call_runtime};
use crate::type_mapping::kind_code;
use cranelift_codegen::ir::{InstBuilder, MemFlagsData, Value, types};
use pseudolearn_aot_rt::{
    CELL_SLOT_BYTES, CELL_SLOT_READABLE_OFFSET, CELL_SLOT_WORD_OFFSET, KIND_REFERENCE,
};
use pseudolearn_ir::{Function, InstructionId, IrType, Operand, Operation, ValueId};
use std::collections::HashSet;

pub(crate) fn loop_instructions(function: &Function) -> Vec<InstructionId> {
    let mut uses = LoopUses::default();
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
    for instruction in loop_instructions(lowering.function) {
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
        lowering.loop_cells.insert(instruction, cell);
    }
    Ok(())
}

pub(crate) fn reset_cell(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    cell: Value,
) -> Result<(), CodegenError> {
    let Some(Operand::Type(stored)) = instruction.operands.first() else {
        return Err(CodegenError::InvalidModule("cell.local without type"));
    };
    let absent = absent_word(stored)?;
    let layout = lowering.environment.layout;
    let flags = MemFlagsData::trusted();
    let slot_bytes = i64::try_from(CELL_SLOT_BYTES)
        .map_err(|_| CodegenError::InvalidModule("cell slot size out of range"))?;
    let word_offset = i32::try_from(CELL_SLOT_WORD_OFFSET)
        .map_err(|_| CodegenError::InvalidModule("cell slot offset out of range"))?;
    let readable_offset = i32::try_from(CELL_SLOT_READABLE_OFFSET)
        .map_err(|_| CodegenError::InvalidModule("cell slot offset out of range"))?;
    let wide = lowering.builder.ins().uextend(types::I64, cell);
    let index = lowering.builder.ins().iadd_imm_s(wide, -1);
    let table =
        lowering
            .builder
            .ins()
            .load(types::I64, flags, lowering.context, layout.cells_pointer);
    let scaled = lowering.builder.ins().imul_imm_s(index, slot_bytes);
    let slot = lowering.builder.ins().iadd(table, scaled);
    let absent_value = lowering.builder.ins().iconst(types::I64, absent);
    let zero = lowering.builder.ins().iconst(types::I64, 0);
    lowering
        .builder
        .ins()
        .store(flags, absent_value, slot, word_offset);
    lowering
        .builder
        .ins()
        .store(flags, zero, slot, readable_offset);
    bind_result(lowering, instruction, cell);
    Ok(())
}

fn absent_word(stored: &IrType) -> Result<i64, CodegenError> {
    let word: u64 = match stored {
        IrType::I64 => 0,
        IrType::F64 => f64::NAN.to_bits(),
        IrType::Bool => 2,
        IrType::Char => u64::from(u32::MAX),
        _ => return Err(CodegenError::InvalidModule("non-scalar loop cell")),
    };
    Ok(i64::from_ne_bytes(word.to_ne_bytes()))
}

fn publish_scalar(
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

#[derive(Default)]
struct LoopUses {
    used: HashSet<ValueId>,
    rejected: HashSet<ValueId>,
}

impl LoopUses {
    fn record(&mut self, operation: Option<Operation>, position: usize, operand: &Operand) {
        match operand {
            Operand::FunctionTarget { arguments, .. }
                if matches!(
                    operation,
                    Some(Operation::Call | Operation::CallVirtual | Operation::CallIndirect)
                ) =>
            {
                self.used.extend(arguments.iter().copied());
            }
            Operand::Value(value)
                if position == 0
                    && matches!(
                        operation,
                        Some(Operation::CellLoad | Operation::CellLoadRaw | Operation::CellStore)
                    ) =>
            {
                self.used.insert(*value);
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
        self.used.contains(&value) && !self.rejected.contains(&value)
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
