#![forbid(unsafe_code)]

use crate::abi_signatures::Entry;
use crate::error::CodegenError;
use crate::inline_memory::spill_words_slot;
use crate::lower_text::value_type_of;
use crate::lowering::{Instruction, Lowering, bind_result, operand_value};
use crate::runtime_calls::{RuntimeCall, call_runtime};
use crate::shadow_stack::{pop_roots, push_roots};
use crate::word_conversion::to_word;
use cranelift_codegen::ir::{InstBuilder, Value, types};
use pseudolearn_ir::{IrType, Operand, Operation, ValueId};

pub(crate) const OPERATIONS: &[Operation] = &[Operation::EffectCall, Operation::EffectAwait];

const FIRST_ARGUMENT: usize = 4;

struct EffectShape<'operands> {
    identity: &'operands str,
    result_type: &'operands IrType,
    source_node: u32,
}

pub(crate) fn lower(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let shape = shape_of(instruction)?;
    let operation = pseudolearn_aot_rt::effect_operation_index(shape.identity)
        .ok_or(CodegenError::InvalidModule("unknown effect operation"))?;
    let first_cell = check_arity(instruction, shape.identity)?;
    let class = result_class(lowering, shape.result_type)?;
    let mut words = vec![
        capability_word(lowering, instruction)?,
        constant_word(lowering, u64::from(shape.source_node)),
        constant_word(lowering, u64::from(class)),
    ];
    let buffered = append_operand_words(lowering, instruction, first_cell, &mut words)?;
    let (slot, buffer) = spill_words_slot(lowering, &words)?;
    for (identifier, offset) in buffered {
        lowering
            .buffer_cell_slots
            .insert(identifier, (slot, offset));
    }
    let descriptor = lowering
        .builder
        .ins()
        .iconst(types::I32, i64::from(operation));
    let call = RuntimeCall {
        target: entry_target(instruction.operation, shape.identity)?,
        code_name: "internalFault",
        span: instruction.span,
        operands: &[descriptor, buffer],
    };
    let frame = push_roots(lowering, instruction)?;
    let result = call_runtime(lowering, &call)?;
    pop_roots(lowering, frame);
    bind_result(lowering, instruction, result);
    Ok(())
}

fn entry_target(operation: Operation, identity: &str) -> Result<Entry, CodegenError> {
    if operation == Operation::EffectAwait {
        return Ok(Entry::EffectAwait);
    }
    let pure = pseudolearn_aot_rt::effect_operation_is_pure(identity)
        .ok_or(CodegenError::InvalidModule("unknown effect operation"))?;
    Ok(if pure {
        Entry::LibraryCall
    } else {
        Entry::EffectCall
    })
}

fn check_arity(instruction: &Instruction<'_>, identity: &str) -> Result<usize, CodegenError> {
    let (arguments, cells) = pseudolearn_aot_rt::effect_operation_cells(identity)
        .ok_or(CodegenError::InvalidModule("unknown effect operation"))?;
    let first_cell = FIRST_ARGUMENT
        .checked_add(arguments)
        .ok_or(CodegenError::InvalidModule("effect call arity"))?;
    let expected = first_cell.checked_add(cells);
    if expected == Some(instruction.operands.len()) {
        return Ok(first_cell);
    }
    Err(CodegenError::InvalidModule("effect call arity"))
}

fn shape_of<'operands>(
    instruction: &Instruction<'operands>,
) -> Result<EffectShape<'operands>, CodegenError> {
    let (
        Some(Operand::Identifier(identity)),
        Some(Operand::Type(result_type)),
        Some(Operand::Identifier(source)),
    ) = (
        instruction.operands.get(1),
        instruction.operands.get(2),
        instruction.operands.get(3),
    )
    else {
        return Err(CodegenError::InvalidModule("effect call operands"));
    };
    let source_node = source
        .strip_prefix('n')
        .and_then(|digits| digits.parse().ok())
        .ok_or(CodegenError::InvalidModule("effect call source"))?;
    Ok(EffectShape {
        identity,
        result_type,
        source_node,
    })
}

fn constant_word(lowering: &mut Lowering<'_, '_>, word: u64) -> Value {
    let signed = i64::from_ne_bytes(word.to_ne_bytes());
    lowering.builder.ins().iconst(types::I64, signed)
}

fn operand_word(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    position: usize,
) -> Result<Value, CodegenError> {
    let Some(Operand::Value(identifier)) = instruction.operands.get(position) else {
        return Err(CodegenError::InvalidModule("effect operand is not a value"));
    };
    let value_type = value_type_of(lowering, *identifier)?;
    let value = operand_value(lowering, instruction, position)?;
    to_word(lowering, value, &value_type)
}

fn capability_word(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<Value, CodegenError> {
    operand_word(lowering, instruction, 0)
}

fn append_operand_words(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    first_cell: usize,
    words: &mut Vec<Value>,
) -> Result<Vec<(ValueId, i32)>, CodegenError> {
    let mut buffered = Vec::new();
    for position in FIRST_ARGUMENT..instruction.operands.len() {
        let is_buffer_cell = instruction.operation == Operation::EffectCall
            && position >= first_cell
            && matches!(
                instruction.operands.get(position),
                Some(Operand::Value(identifier)) if lowering.buffer_cells.contains(identifier)
            );
        if is_buffer_cell
            && let Some(Operand::Value(identifier)) = instruction.operands.get(position)
        {
            let offset = words
                .len()
                .checked_mul(8)
                .and_then(|bytes| i32::try_from(bytes).ok())
                .ok_or(CodegenError::InvalidModule("operand buffer too large"))?;
            words.push(constant_word(lowering, 0));
            buffered.push((*identifier, offset));
        } else {
            words.push(operand_word(lowering, instruction, position)?);
        }
    }
    Ok(buffered)
}

fn result_class(lowering: &Lowering<'_, '_>, result_type: &IrType) -> Result<u32, CodegenError> {
    let IrType::Object(name) = result_type else {
        return Ok(0);
    };
    let index = lowering
        .environment
        .classes
        .class_index(name)
        .ok_or(CodegenError::InvalidModule("unknown effect result class"))?;
    u32::try_from(index).map_err(|_| CodegenError::InvalidModule("unknown effect result class"))
}
