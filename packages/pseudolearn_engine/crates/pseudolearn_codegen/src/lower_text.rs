#![forbid(unsafe_code)]

use crate::abi_signatures::Entry;
use crate::error::CodegenError;
use crate::inline_memory::{
    begin_fast_path, branch_unless, finish_fast_path, heap_base, is_present,
};
use crate::lower_scalars::{predicate_of, signed_condition};
use crate::lowering::{Instruction, Lowering, bind_result, jump_to_trap, operand_value};
use crate::runtime_calls::{RuntimeCall, call_runtime};
use crate::shadow_stack::{pop_roots, push_roots};
use crate::type_mapping::kind_code;
use crate::word_conversion::to_word;
use cranelift_codegen::ir::{BlockArg, InstBuilder, MemFlagsData, Value, types};
use pseudolearn_aot_rt::{
    CHARACTER_OPERAND_FLAG, STRING_LENGTH_WORD_OFFSET, TEXT_LENGTH, TEXT_TO_INTEGER, TEXT_TO_REAL,
};
use pseudolearn_ir::{IrType, Operand, Operation, ValueId};

pub(crate) const OPERATIONS: &[Operation] = &[
    Operation::ConstStr,
    Operation::TextConcat,
    Operation::TextLength,
    Operation::TextCharAt,
    Operation::TextCmp,
    Operation::TextFormat,
    Operation::TextQuote,
    Operation::TextToInteger,
    Operation::TextToReal,
];

pub(crate) fn lower(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    match instruction.operation {
        Operation::ConstStr => crate::literals::lower_literal(lowering, instruction),
        Operation::TextConcat => lower_concatenation(lowering, instruction),
        Operation::TextLength => lower_length(lowering, instruction),
        Operation::TextToInteger => lower_query(lowering, instruction, TEXT_TO_INTEGER),
        Operation::TextToReal => lower_real_query(lowering, instruction),
        Operation::TextCharAt => lower_character_at(lowering, instruction),
        Operation::TextCmp => lower_comparison(lowering, instruction),
        Operation::TextQuote => {
            let handle = operand_value(lowering, instruction, 0)?;
            allocating_call(lowering, instruction, (Entry::TextQuote, &[handle]))
        }
        _ => lower_format(lowering, instruction),
    }
}

fn call_text(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    (target, operands): (Entry, &[Value]),
) -> Result<Value, CodegenError> {
    let call = RuntimeCall {
        target,
        code_name: "stringToNumberConversionFailed",
        span: instruction.span,
        operands,
    };
    call_runtime(lowering, &call)
}

fn allocating_call(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    (target, operands): (Entry, &[Value]),
) -> Result<(), CodegenError> {
    let frame = push_roots(lowering, instruction)?;
    let word = call_text(lowering, instruction, (target, operands))?;
    pop_roots(lowering, frame);
    let handle = lowering.builder.ins().ireduce(types::I32, word);
    bind_result(lowering, instruction, handle);
    Ok(())
}

fn text_operand(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    position: usize,
) -> Result<Value, CodegenError> {
    let value = operand_value(lowering, instruction, position)?;
    let is_character = matches!(
        instruction.operands.get(position),
        Some(Operand::Value(identifier)) if lowering.types.get(identifier) == Some(&IrType::Char)
    );
    let wide = lowering.builder.ins().uextend(types::I64, value);
    if is_character {
        let flag = i64::try_from(CHARACTER_OPERAND_FLAG)
            .map_err(|_| CodegenError::InvalidModule("character flag"))?;
        return Ok(lowering.builder.ins().iadd_imm_s(wide, flag));
    }
    Ok(wide)
}

fn lower_concatenation(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let left = text_operand(lowering, instruction, 0)?;
    let right = text_operand(lowering, instruction, 1)?;
    allocating_call(lowering, instruction, (Entry::TextConcat, &[left, right]))
}

fn lower_length(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let is_character = matches!(
        instruction.operands.first(),
        Some(Operand::Value(identifier)) if lowering.types.get(identifier) == Some(&IrType::Char)
    );
    if is_character {
        return lower_query(lowering, instruction, TEXT_LENGTH);
    }
    let handle = operand_value(lowering, instruction, 0)?;
    let joined = begin_fast_path(lowering, Some(types::I64));
    let present = is_present(lowering, handle);
    branch_unless(lowering, present, joined.slow);
    let (_, base) = heap_base(lowering, handle);
    let offset = STRING_LENGTH_WORD_OFFSET
        .checked_mul(8)
        .and_then(|bytes| i32::try_from(bytes).ok())
        .ok_or(CodegenError::InvalidModule("string length offset overflow"))?;
    let length = lowering
        .builder
        .ins()
        .load(types::I64, MemFlagsData::trusted(), base, offset);
    lowering
        .builder
        .ins()
        .jump(joined.merge, &[BlockArg::Value(length)]);
    lowering.builder.switch_to_block(joined.slow);
    emit_length_slow(lowering, instruction, handle)?;
    let merged = finish_fast_path(lowering, &joined)
        .ok_or(CodegenError::InvalidModule("missing text length"))?;
    bind_result(lowering, instruction, merged);
    Ok(())
}

fn emit_length_slow(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    handle: Value,
) -> Result<(), CodegenError> {
    let wide = lowering.builder.ins().uextend(types::I64, handle);
    let selector = lowering
        .builder
        .ins()
        .iconst(types::I32, i64::from(TEXT_LENGTH));
    let _ = call_text(lowering, instruction, (Entry::TextQuery, &[selector, wide]))?;
    jump_to_trap(lowering, "internalFault", instruction.span)
}

fn lower_query(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    query: u32,
) -> Result<(), CodegenError> {
    let handle = text_operand(lowering, instruction, 0)?;
    let selector = lowering.builder.ins().iconst(types::I32, i64::from(query));
    let word = call_text(
        lowering,
        instruction,
        (Entry::TextQuery, &[selector, handle]),
    )?;
    bind_result(lowering, instruction, word);
    Ok(())
}

fn lower_real_query(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let handle = text_operand(lowering, instruction, 0)?;
    let selector = lowering
        .builder
        .ins()
        .iconst(types::I32, i64::from(TEXT_TO_REAL));
    let word = call_text(
        lowering,
        instruction,
        (Entry::TextQuery, &[selector, handle]),
    )?;
    let real = lowering
        .builder
        .ins()
        .bitcast(types::F64, MemFlagsData::new(), word);
    bind_result(lowering, instruction, real);
    Ok(())
}

fn lower_character_at(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let handle = text_operand(lowering, instruction, 0)?;
    let position = operand_value(lowering, instruction, 1)?;
    let word = call_text(
        lowering,
        instruction,
        (Entry::TextCharacter, &[handle, position]),
    )?;
    let character = lowering.builder.ins().ireduce(types::I32, word);
    bind_result(lowering, instruction, character);
    Ok(())
}

fn lower_comparison(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let predicate = predicate_of(instruction)?;
    let left = text_operand(lowering, instruction, 1)?;
    let right = text_operand(lowering, instruction, 2)?;
    let sign = call_text(lowering, instruction, (Entry::TextCompare, &[left, right]))?;
    let result = lowering
        .builder
        .ins()
        .icmp_imm_s(signed_condition(predicate), sign, 0);
    bind_result(lowering, instruction, result);
    Ok(())
}

fn lower_format(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let Some(Operand::Value(identifier)) = instruction.operands.first() else {
        return Err(CodegenError::InvalidModule("text.format without value"));
    };
    let value_type = value_type_of(lowering, *identifier)?;
    let value = operand_value(lowering, instruction, 0)?;
    let word = to_word(lowering, value, &value_type)?;
    let kind = kind_code(&value_type).ok_or(CodegenError::InvalidModule("format of unit"))?;
    let profile = crate::lower_io::profile_bits(lowering, instruction);
    let descriptor = lowering
        .builder
        .ins()
        .iconst(types::I32, i64::from(kind | profile));
    allocating_call(
        lowering,
        instruction,
        (Entry::TextFormat, &[word, descriptor]),
    )
}

pub(crate) fn value_type_of(
    lowering: &Lowering<'_, '_>,
    identifier: ValueId,
) -> Result<IrType, CodegenError> {
    lowering
        .types
        .get(&identifier)
        .cloned()
        .ok_or(CodegenError::InvalidModule("untyped operand"))
}
