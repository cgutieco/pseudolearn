use crate::abi_signatures::Entry;
use crate::error::CodegenError;
use crate::inline_memory::{begin_fast_path, branch_unless, finish_fast_path, is_present};
use crate::lowering::{Instruction, Lowering, bind_result};
use crate::runtime_calls::{RuntimeCall, call_runtime};
use crate::shadow_stack::{pop_roots, push_roots};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{BlockArg, GlobalValue, InstBuilder, MemFlagsData, types};
use cranelift_module::{DataDescription, DataId, Linkage, Module as ClifModule};
use cranelift_object::ObjectModule;
use pseudolearn_ir::{Module, Operand, Operation};
use std::collections::BTreeSet;

pub(crate) fn define_literals(
    object: &mut ObjectModule,
    module: &Module,
) -> Result<Vec<(String, DataId)>, CodegenError> {
    let mut contents = BTreeSet::new();
    for function in &module.functions {
        for block in &function.blocks {
            for instruction in &block.instructions {
                collect_literal(function, *instruction, &mut contents);
            }
        }
    }
    let mut defined = Vec::new();
    for (position, content) in contents.into_iter().enumerate() {
        let name = format!("__pl_str_{position}");
        let storage = object
            .declare_data(&name, Linkage::Local, false, false)
            .map_err(CodegenError::backend)?;
        let mut description = DataDescription::new();
        let mut bytes = content.as_bytes().to_vec();
        bytes.push(0);
        description.define(bytes.into_boxed_slice());
        object
            .define_data(storage, &description)
            .map_err(CodegenError::backend)?;
        defined.push((content, storage));
    }
    Ok(defined)
}

pub(crate) fn import_literals(
    object: &mut ObjectModule,
    clif: &mut cranelift_codegen::ir::Function,
    literals: &[(String, DataId)],
) -> std::collections::HashMap<String, (u32, GlobalValue)> {
    literals
        .iter()
        .enumerate()
        .map(|(ordinal, (content, storage))| {
            (
                content.clone(),
                (
                    u32::try_from(ordinal).unwrap_or(u32::MAX),
                    object.declare_data_in_func(*storage, clif),
                ),
            )
        })
        .collect()
}

fn collect_literal(
    function: &pseudolearn_ir::Function,
    instruction: pseudolearn_ir::InstructionId,
    contents: &mut BTreeSet<String>,
) {
    if function.columns.operation(instruction) != Some(Operation::ConstStr) {
        return;
    }
    if let Some(Operand::LiteralStr(content)) = function.columns.operands(instruction).first() {
        contents.insert(content.clone());
    }
}

pub(crate) fn lower_literal(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let Some(Operand::LiteralStr(content)) = instruction.operands.first() else {
        return Err(CodegenError::InvalidModule("const.str without literal"));
    };
    let (ordinal, global) = lowering
        .environment
        .literals
        .get(content)
        .copied()
        .ok_or(CodegenError::InvalidModule("undeclared literal"))?;
    if ordinal == u32::MAX || u32::try_from(content.len()).is_err() {
        return lower_literal_fallback(lowering, instruction, global, content.len());
    }
    lower_literal_slot(lowering, instruction, (ordinal, global), content.len())
}

fn lower_literal_slot(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    entry: (u32, GlobalValue),
    byte_length: usize,
) -> Result<(), CodegenError> {
    let (ordinal, global) = entry;
    let joined = begin_fast_path(lowering, Some(types::I32));
    let cached = load_cached_literal(lowering, ordinal, joined.slow)?;
    lowering
        .builder
        .ins()
        .jump(joined.merge, &[BlockArg::Value(cached)]);
    lowering.builder.switch_to_block(joined.slow);
    let cold = call_literal_slot(lowering, instruction, (ordinal, global), byte_length)?;
    lowering
        .builder
        .ins()
        .jump(joined.merge, &[BlockArg::Value(cold)]);
    let merged = finish_fast_path(lowering, &joined)
        .ok_or(CodegenError::InvalidModule("missing literal handle"))?;
    bind_result(lowering, instruction, merged);
    Ok(())
}

fn load_cached_literal(
    lowering: &mut Lowering<'_, '_>,
    ordinal: u32,
    slow: cranelift_codegen::ir::Block,
) -> Result<cranelift_codegen::ir::Value, CodegenError> {
    let flags = MemFlagsData::trusted();
    let layout = lowering.environment.layout;
    let length = lowering.builder.ins().load(
        types::I64,
        flags,
        lowering.context,
        layout.literal_slots_length,
    );
    let ordinal_value = lowering
        .builder
        .ins()
        .iconst(types::I64, i64::from(ordinal));
    let within = lowering
        .builder
        .ins()
        .icmp(IntCC::UnsignedLessThan, ordinal_value, length);
    branch_unless(lowering, within, slow);
    let pointer = lowering.environment.frontend.pointer_type();
    let table = lowering.builder.ins().load(
        pointer,
        flags,
        lowering.context,
        layout.literal_slots_pointer,
    );
    let byte_offset = i32::try_from(u64::from(ordinal).saturating_mul(4))
        .map_err(|_| CodegenError::InvalidModule("literal slot offset overflow"))?;
    let cached = lowering
        .builder
        .ins()
        .load(types::I32, flags, table, byte_offset);
    let present = is_present(lowering, cached);
    branch_unless(lowering, present, slow);
    Ok(cached)
}

fn call_literal_slot(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    entry: (u32, GlobalValue),
    byte_length: usize,
) -> Result<cranelift_codegen::ir::Value, CodegenError> {
    let pointer = lowering.environment.frontend.pointer_type();
    let address = lowering.builder.ins().symbol_value(pointer, entry.1);
    let packed = (u64::from(entry.0) << 32)
        | u64::try_from(byte_length)
            .map_err(|_| CodegenError::InvalidModule("literal too long"))?;
    let descriptor = lowering
        .builder
        .ins()
        .iconst(types::I64, i64::from_ne_bytes(packed.to_ne_bytes()));
    let frame = push_roots(lowering, instruction)?;
    let word = call_runtime(
        lowering,
        &RuntimeCall {
            target: Entry::TextLiteralSlot,
            code_name: "stringToNumberConversionFailed",
            span: instruction.span,
            operands: &[address, descriptor],
        },
    )?;
    pop_roots(lowering, frame);
    Ok(lowering.builder.ins().ireduce(types::I32, word))
}

fn lower_literal_fallback(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
    global: GlobalValue,
    byte_length: usize,
) -> Result<(), CodegenError> {
    let pointer = lowering.environment.frontend.pointer_type();
    let length =
        i64::try_from(byte_length).map_err(|_| CodegenError::InvalidModule("literal too long"))?;
    let address = lowering.builder.ins().symbol_value(pointer, global);
    let size = lowering.builder.ins().iconst(pointer, length);
    let frame = push_roots(lowering, instruction)?;
    let word = call_runtime(
        lowering,
        &RuntimeCall {
            target: Entry::TextLiteral,
            code_name: "stringToNumberConversionFailed",
            span: instruction.span,
            operands: &[address, size],
        },
    )?;
    pop_roots(lowering, frame);
    let handle = lowering.builder.ins().ireduce(types::I32, word);
    bind_result(lowering, instruction, handle);
    Ok(())
}
