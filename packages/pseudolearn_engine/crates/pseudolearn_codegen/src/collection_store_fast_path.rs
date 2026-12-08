#![forbid(unsafe_code)]

use crate::collection_fast_path::{
    bank_widths, buffer_word_slot, check_index_below, emit_slow_trap, word_bytes,
};
use crate::error::CodegenError;
use crate::inline_memory::{
    begin_fast_path, branch_unless, finish_fast_path, heap_base, is_present,
};
use crate::lowering::{Instruction, Lowering, operand_value};
use crate::word_conversion::to_word;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{Block, InstBuilder, MemFlagsData, Value, types};
use pseudolearn_aot_rt::{
    COLLECTION_LENGTH_OFFSET, COLLECTION_REFERENCES_OFFSET, COLLECTION_SCALARS_OFFSET,
    COLLECTION_SORTING_FLAG,
};
use pseudolearn_ir::Operand;
use pseudolearn_ir::collection_types::CollectionType;

pub(crate) fn lower_vector_store(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    descriptor: &CollectionType,
) -> Result<(), CodegenError> {
    let handle = operand_value(lowering, instruction, 0)?;
    let index = operand_value(lowering, instruction, 1)?;
    let joined = begin_fast_path(lowering, None);
    let present = is_present(lowering, handle);
    branch_unless(lowering, present, joined.slow);
    let (words, base) = heap_base(lowering, handle);
    check_not_sorting(lowering, base, joined.slow)?;
    check_index_below(
        lowering,
        base,
        index,
        (COLLECTION_LENGTH_OFFSET, joined.slow),
    )?;
    store_banks(lowering, instruction, (words, base), (index, descriptor))?;
    lowering.builder.ins().jump(joined.merge, &[]);
    emit_slow_trap(lowering, instruction, joined.slow)?;
    finish_fast_path(lowering, &joined);
    Ok(())
}

fn check_not_sorting(
    lowering: &mut Lowering<'_, '_>,
    base: Value,
    slow: Block,
) -> Result<(), CodegenError> {
    let header = lowering
        .builder
        .ins()
        .load(types::I64, MemFlagsData::trusted(), base, 0);
    let flag = i64::try_from(COLLECTION_SORTING_FLAG)
        .map_err(|_| CodegenError::InvalidModule("sorting flag overflow"))?;
    let mask = lowering.builder.ins().iconst(types::I64, flag);
    let masked = lowering.builder.ins().band(header, mask);
    let unlocked = lowering.builder.ins().icmp_imm_s(IntCC::Equal, masked, 0);
    branch_unless(lowering, unlocked, slow);
    Ok(())
}

fn store_banks(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    memory: (Value, Value),
    target: (Value, &CollectionType),
) -> Result<(), CodegenError> {
    let (index, descriptor) = target;
    let (scalar_width, reference_width) = bank_widths(descriptor);
    if scalar_width > 0 {
        let bank = lowering.builder.ins().load(
            types::I64,
            MemFlagsData::trusted(),
            memory.1,
            word_bytes(COLLECTION_SCALARS_OFFSET)?,
        );
        store_bank_range(
            lowering,
            instruction,
            (memory.0, bank),
            (index, 0, scalar_width),
        )?;
    }
    if reference_width > 0 {
        let bank = lowering.builder.ins().load(
            types::I64,
            MemFlagsData::trusted(),
            memory.1,
            word_bytes(COLLECTION_REFERENCES_OFFSET)?,
        );
        store_bank_range(
            lowering,
            instruction,
            (memory.0, bank),
            (index, scalar_width, reference_width),
        )?;
    }
    Ok(())
}

fn store_bank_range(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    memory: (Value, Value),
    range: (Value, usize, usize),
) -> Result<(), CodegenError> {
    let (index, start_leaf, width) = range;
    for column in 0..width {
        let operand_position = 2_usize
            .checked_add(start_leaf)
            .and_then(|offset| offset.checked_add(column))
            .ok_or(CodegenError::InvalidModule("collection operand overflow"))?;
        let word = operand_word(lowering, instruction, operand_position)?;
        let slot = buffer_word_slot(lowering, memory, index, (width, column))?;
        lowering
            .builder
            .ins()
            .store(MemFlagsData::trusted(), word, slot, 0);
    }
    Ok(())
}

fn operand_word(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    position: usize,
) -> Result<Value, CodegenError> {
    let Some(Operand::Value(identifier)) = instruction.operands.get(position) else {
        return Err(CodegenError::InvalidModule(
            "collection store operand missing",
        ));
    };
    let kind = lowering
        .types
        .get(identifier)
        .cloned()
        .ok_or(CodegenError::InvalidModule(
            "collection operand type missing",
        ))?;
    let value = operand_value(lowering, instruction, position)?;
    to_word(lowering, value, &kind)
}
