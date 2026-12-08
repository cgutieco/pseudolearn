#![forbid(unsafe_code)]

use crate::error::CodegenError;
use crate::inline_memory::{
    begin_fast_path, branch_unless, element_slot, finish_fast_path, heap_base, is_present,
};
use crate::lower_collections::call_slow;
use crate::lowering::{Instruction, Lowering, bind_result, jump_to_trap, operand_value};
use crate::type_mapping::clif_type;
use crate::word_conversion::from_word;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{Block, BlockArg, InstBuilder, MemFlagsData, Value, types};
use pseudolearn_aot_rt::{
    COLLECTION_BUFFER_OFFSET, COLLECTION_LENGTH_OFFSET, COLLECTION_REFERENCES_OFFSET,
    COLLECTION_SCALARS_OFFSET, COLLECTION_VERSION_OFFSET, DICTIONARY_OCCUPIED_OFFSET,
    DICTIONARY_USED_OFFSET,
};
use pseudolearn_ir::collection_types::CollectionType;
use pseudolearn_ir::{IrType, Operand, ValueClass};

pub(crate) fn lower_length(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    lower_header_word(lowering, instruction, COLLECTION_LENGTH_OFFSET)
}

pub(crate) fn lower_version(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    lower_header_word(lowering, instruction, COLLECTION_VERSION_OFFSET)
}

fn lower_header_word(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    word_offset: usize,
) -> Result<(), CodegenError> {
    let handle = operand_value(lowering, instruction, 0)?;
    let joined = begin_fast_path(lowering, Some(types::I64));
    let present = is_present(lowering, handle);
    branch_unless(lowering, present, joined.slow);
    let (_, base) = heap_base(lowering, handle);
    let bytes = word_bytes(word_offset)?;
    let value = lowering
        .builder
        .ins()
        .load(types::I64, MemFlagsData::trusted(), base, bytes);
    lowering
        .builder
        .ins()
        .jump(joined.merge, &[BlockArg::Value(value)]);
    emit_slow_trap(lowering, instruction, joined.slow)?;
    let merged = finish_fast_path(lowering, &joined)
        .ok_or(CodegenError::InvalidModule("missing collection header"))?;
    bind_result(lowering, instruction, merged);
    Ok(())
}

pub(crate) fn lower_check(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let handle = operand_value(lowering, instruction, 0)?;
    let expected = operand_value(lowering, instruction, 1)?;
    let joined = begin_fast_path(lowering, None);
    let present = is_present(lowering, handle);
    branch_unless(lowering, present, joined.slow);
    let (_, base) = heap_base(lowering, handle);
    let bytes = word_bytes(COLLECTION_VERSION_OFFSET)?;
    let version = lowering
        .builder
        .ins()
        .load(types::I64, MemFlagsData::trusted(), base, bytes);
    let matches = lowering.builder.ins().icmp(IntCC::Equal, version, expected);
    branch_unless(lowering, matches, joined.slow);
    lowering.builder.ins().jump(joined.merge, &[]);
    emit_slow_trap(lowering, instruction, joined.slow)?;
    finish_fast_path(lowering, &joined);
    Ok(())
}

pub(crate) fn lower_load(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    descriptor: &CollectionType,
) -> Result<(), CodegenError> {
    let result_kind = result_type(lowering, instruction)?;
    let Some(Operand::LiteralI64(leaf_raw)) = instruction.operands.get(3) else {
        return Err(CodegenError::InvalidModule("collection leaf missing"));
    };
    let leaf = usize::try_from(*leaf_raw)
        .map_err(|_| CodegenError::InvalidModule("collection leaf out of range"))?;
    let handle = operand_value(lowering, instruction, 1)?;
    let index = operand_value(lowering, instruction, 2)?;
    let joined = begin_fast_path(lowering, clif_type(&result_kind));
    let (words, base) = check_load_bounds(lowering, (handle, index), descriptor, joined.slow)?;
    let slot = leaf_slot(lowering, (words, base), index, (descriptor, leaf))?;
    let raw = lowering
        .builder
        .ins()
        .load(types::I64, MemFlagsData::trusted(), slot, 0);
    let value = from_word(lowering, raw, &result_kind)?;
    lowering
        .builder
        .ins()
        .jump(joined.merge, &[BlockArg::Value(value)]);
    emit_slow_trap(lowering, instruction, joined.slow)?;
    let merged = finish_fast_path(lowering, &joined).ok_or(CodegenError::InvalidModule(
        "missing loaded collection value",
    ))?;
    bind_result(lowering, instruction, merged);
    Ok(())
}

fn check_load_bounds(
    lowering: &mut Lowering<'_, '_>,
    access: (Value, Value),
    descriptor: &CollectionType,
    slow: Block,
) -> Result<(Value, Value), CodegenError> {
    let (handle, index) = access;
    let present = is_present(lowering, handle);
    branch_unless(lowering, present, slow);
    let (words, base) = heap_base(lowering, handle);
    if descriptor.key.is_none() {
        check_index_below(lowering, base, index, (COLLECTION_LENGTH_OFFSET, slow))?;
        return Ok((words, base));
    }
    check_index_below(lowering, base, index, (DICTIONARY_USED_OFFSET, slow))?;
    let occupied_offset = word_bytes(DICTIONARY_OCCUPIED_OFFSET)?;
    let occupied_bank =
        lowering
            .builder
            .ins()
            .load(types::I64, MemFlagsData::trusted(), base, occupied_offset);
    let occupied_slot = buffer_word_slot(lowering, (words, occupied_bank), index, (1, 0))?;
    let flag = lowering
        .builder
        .ins()
        .load(types::I64, MemFlagsData::trusted(), occupied_slot, 0);
    let active = lowering.builder.ins().icmp_imm_s(IntCC::NotEqual, flag, 0);
    branch_unless(lowering, active, slow);
    Ok((words, base))
}

pub(crate) fn check_index_below(
    lowering: &mut Lowering<'_, '_>,
    base: Value,
    index: Value,
    target: (usize, Block),
) -> Result<(), CodegenError> {
    let bytes = word_bytes(target.0)?;
    let bound = lowering
        .builder
        .ins()
        .load(types::I64, MemFlagsData::trusted(), base, bytes);
    let within = lowering
        .builder
        .ins()
        .icmp(IntCC::UnsignedLessThan, index, bound);
    branch_unless(lowering, within, target.1);
    Ok(())
}

fn leaf_slot(
    lowering: &mut Lowering<'_, '_>,
    memory: (Value, Value),
    index: Value,
    target: (&CollectionType, usize),
) -> Result<Value, CodegenError> {
    let (descriptor, leaf) = target;
    let (scalar_width, reference_width) = bank_widths(descriptor);
    let (bank_offset, width, column) = if leaf < scalar_width {
        (COLLECTION_SCALARS_OFFSET, scalar_width, leaf)
    } else {
        (
            COLLECTION_REFERENCES_OFFSET,
            reference_width,
            leaf.checked_sub(scalar_width)
                .ok_or(CodegenError::InvalidModule("collection leaf out of range"))?,
        )
    };
    let bank = lowering.builder.ins().load(
        types::I64,
        MemFlagsData::trusted(),
        memory.1,
        word_bytes(bank_offset)?,
    );
    buffer_word_slot(lowering, (memory.0, bank), index, (width, column))
}

pub(crate) fn buffer_word_slot(
    lowering: &mut Lowering<'_, '_>,
    memory: (Value, Value),
    index: Value,
    layout: (usize, usize),
) -> Result<Value, CodegenError> {
    let (width, column) = layout;
    let scaled = if width == 1 {
        index
    } else {
        let width_imm = i64::try_from(width)
            .map_err(|_| CodegenError::InvalidModule("collection width overflow"))?;
        lowering.builder.ins().imul_imm_s(index, width_imm)
    };
    let constant = COLLECTION_BUFFER_OFFSET
        .checked_add(column)
        .and_then(|offset| i64::try_from(offset).ok())
        .ok_or(CodegenError::InvalidModule("collection offset overflow"))?;
    let with_bank = lowering.builder.ins().iadd(memory.1, scaled);
    let word_index = lowering.builder.ins().iadd_imm_s(with_bank, constant);
    Ok(element_slot(lowering, memory.0, word_index))
}

pub(crate) fn emit_slow_trap(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    slow: Block,
) -> Result<(), CodegenError> {
    lowering.builder.switch_to_block(slow);
    let _ = call_slow(lowering, instruction)?;
    jump_to_trap(lowering, "internalFault", instruction.span)
}

pub(crate) fn bank_widths(descriptor: &CollectionType) -> (usize, usize) {
    let references = descriptor
        .leaves
        .iter()
        .filter(|kind| kind.value_class() == ValueClass::Reference)
        .count();
    (
        descriptor.leaves.len().saturating_sub(references),
        references,
    )
}

fn result_type(
    lowering: &Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<IrType, CodegenError> {
    instruction
        .result
        .and_then(|identifier| lowering.types.get(&identifier))
        .cloned()
        .ok_or(CodegenError::InvalidModule(
            "collection load result missing",
        ))
}

pub(crate) fn word_bytes(word_offset: usize) -> Result<i32, CodegenError> {
    word_offset
        .checked_mul(8)
        .and_then(|bytes| i32::try_from(bytes).ok())
        .ok_or(CodegenError::InvalidModule("collection offset overflow"))
}
