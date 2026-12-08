#![forbid(unsafe_code)]

use crate::abi_signatures::Entry;
use crate::block_accounting::charge_block_mass;
use crate::block_order::reverse_postorder;
use crate::definition::Definition;
use crate::error::CodegenError;
use crate::fault_table::FaultTable;
use crate::instruction_dispatch::lower_instruction;
use crate::liveness::live_roots;
use crate::lowering::{FunctionEnvironment, Instruction, Lowering, finish_cold_blocks};
use crate::runtime_calls::{RuntimeCall, call_runtime};
use crate::type_mapping::clif_type;
use cranelift_codegen::ir::{Function as ClifFunction, InstBuilder, MemFlagsData, types};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use pseudolearn_aot_rt::CollectionCommand;
use pseudolearn_ir::collection_types::{NaturalSortKind, natural_sort_target};
use pseudolearn_ir::{BlockId, Function, IrType};
use std::collections::HashMap;

pub(crate) fn compile_function<'program>(
    function: &'program Function,
    environment: &'program FunctionEnvironment<'program>,
    clif: &mut ClifFunction,
    faults: &'program mut FaultTable,
) -> Result<(), CodegenError> {
    if let Some(kind) = natural_sort_target(function, environment.module) {
        return compile_natural_sort(function, environment, (clif, faults), kind);
    }
    let mut builder_context = FunctionBuilderContext::new();
    let builder = FunctionBuilder::new(clif, &mut builder_context);
    let mut lowering = start_function(builder, function, environment, faults)?;
    for identifier in reverse_postorder(function) {
        lower_block(&mut lowering, identifier)?;
    }
    finish_cold_blocks(&mut lowering)?;
    lowering.builder.seal_all_blocks();
    lowering.builder.finalize(environment.frontend);
    Ok(())
}

fn compile_natural_sort<'program>(
    function: &'program Function,
    environment: &'program FunctionEnvironment<'program>,
    output: (&mut ClifFunction, &'program mut FaultTable),
    kind: NaturalSortKind,
) -> Result<(), CodegenError> {
    let (clif, faults) = output;
    let mut builder_context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(clif, &mut builder_context);
    let entry = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    builder.switch_to_block(entry);
    let entry_values = builder.block_params(entry).to_vec();
    let context = *entry_values
        .first()
        .ok_or(CodegenError::InvalidModule("sort without context"))?;
    let handle = *entry_values
        .get(1)
        .ok_or(CodegenError::InvalidModule("sort without receiver"))?;
    let mut lowering = initial_state(
        builder,
        function,
        environment,
        (faults, context, HashMap::new()),
    );
    enter_frame(&mut lowering);
    emit_natural_sort_call(&mut lowering, handle, kind)?;
    leave_frame(&mut lowering);
    crate::lowering::emit_return_zero(&mut lowering);
    finish_cold_blocks(&mut lowering)?;
    lowering.builder.seal_all_blocks();
    lowering.builder.finalize(environment.frontend);
    Ok(())
}

fn emit_natural_sort_call(
    lowering: &mut Lowering<'_, '_>,
    handle: cranelift_codegen::ir::Value,
    kind: NaturalSortKind,
) -> Result<(), CodegenError> {
    let one = lowering.builder.ins().iconst(types::I64, 1);
    let zero = lowering.builder.ins().iconst(types::I64, 0);
    let absent_key = lowering
        .builder
        .ins()
        .iconst(types::I64, i64::from(u32::MAX));
    let kind_word = lowering
        .builder
        .ins()
        .iconst(types::I64, i64::from(kind.code()));
    let receiver = lowering.builder.ins().uextend(types::I64, handle);
    let packet = [one, zero, zero, zero, absent_key, kind_word, receiver];
    let buffer = crate::inline_memory::spill_words(lowering, &packet)?;
    let command = lowering
        .builder
        .ins()
        .iconst(types::I32, i64::from(CollectionCommand::SortNatural.code()));
    let operands = [command, buffer];
    let call = RuntimeCall {
        target: Entry::Collection,
        code_name: "collectionLimitExceeded",
        span: lowering.function.declaration_span,
        operands: &operands,
    };
    let _ = call_runtime(lowering, &call)?;
    Ok(())
}

fn leave_frame(lowering: &mut Lowering<'_, '_>) {
    let offset = lowering.environment.layout.frame_depth;
    let context = lowering.context;
    let depth = lowering
        .builder
        .ins()
        .load(types::I32, MemFlagsData::trusted(), context, offset);
    let released = lowering.builder.ins().iadd_imm_s(depth, -1);
    lowering
        .builder
        .ins()
        .store(MemFlagsData::trusted(), released, context, offset);
}

fn start_function<'func, 'program>(
    mut builder: FunctionBuilder<'func>,
    function: &'program Function,
    environment: &'program FunctionEnvironment<'program>,
    faults: &'program mut FaultTable,
) -> Result<Lowering<'func, 'program>, CodegenError> {
    let types = crate::value_types::infer(environment.module, function);
    let entry = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    builder.switch_to_block(entry);
    let entry_values = builder.block_params(entry).to_vec();
    let context = *entry_values
        .first()
        .ok_or(CodegenError::InvalidModule("function without context"))?;
    let mut lowering = initial_state(builder, function, environment, (faults, context, types));
    crate::statement_budget_register::initialize_budget(&mut lowering);
    crate::task_unwinding::prepare(&mut lowering);
    bind_parameters(&mut lowering, entry_values.get(1..).unwrap_or(&[]));
    declare_blocks(&mut lowering);
    enter_frame(&mut lowering);
    crate::cell_frames::enter(&mut lowering)?;
    crate::transport_cells::hoist(&mut lowering)?;
    let first = entry_block(&lowering)?;
    lowering.builder.ins().jump(first, &[]);
    Ok(lowering)
}

fn bind_parameters(lowering: &mut Lowering<'_, '_>, entry_values: &[cranelift_codegen::ir::Value]) {
    let mapped = lowering
        .function
        .parameters
        .iter()
        .filter(|(_, parameter_type)| clif_type(parameter_type).is_some());
    for ((identifier, _), value) in mapped.zip(entry_values) {
        crate::lowering::bind_value(lowering, *identifier, *value);
    }
}

fn declare_blocks(lowering: &mut Lowering<'_, '_>) {
    for block in &lowering.function.blocks {
        let created = lowering.builder.create_block();
        for (identifier, parameter_type) in &block.parameters {
            if let Some(clif) = clif_type(parameter_type) {
                let value = lowering.builder.append_block_param(created, clif);
                lowering.values.insert(*identifier, value);
            }
        }
        for (identifier, parameter_type) in &block.parameters {
            if *parameter_type == IrType::I64 {
                let flag = lowering.builder.append_block_param(created, types::I8);
                lowering
                    .definitions
                    .insert(*identifier, Definition::Flag(flag));
            }
        }
        lowering.blocks.insert(block.identifier, created);
    }
}

fn enter_frame(lowering: &mut Lowering<'_, '_>) {
    let offset = lowering.environment.layout.frame_depth;
    let context = lowering.context;
    let depth = lowering
        .builder
        .ins()
        .load(types::I32, MemFlagsData::trusted(), context, offset);
    let acquired = lowering.builder.ins().iadd_imm_s(depth, 1);
    lowering
        .builder
        .ins()
        .store(MemFlagsData::trusted(), acquired, context, offset);
    if let Some(unwinding) = lowering.unwinding.as_mut() {
        unwinding.depth = Some(acquired);
    }
}

fn lower_block(lowering: &mut Lowering<'_, '_>, identifier: BlockId) -> Result<(), CodegenError> {
    let function = lowering.function;
    let block = function
        .block(identifier)
        .ok_or(CodegenError::InvalidModule("unknown block"))?;
    let created = *lowering
        .blocks
        .get(&identifier)
        .ok_or(CodegenError::InvalidModule("undeclared block"))?;
    lowering.builder.switch_to_block(created);
    crate::task_unwinding::define_block_parameters(lowering, block);
    crate::dominated_facts::enter_block(lowering, identifier);
    charge_block_mass(lowering, block)?;
    for instruction_id in &block.instructions {
        let columns = &function.columns;
        let operation = columns
            .operation(*instruction_id)
            .ok_or(CodegenError::InvalidModule("instruction without operation"))?;
        let instruction = Instruction {
            identifier: *instruction_id,
            operation,
            operands: columns.operands(*instruction_id),
            result: columns.result(*instruction_id),
            span: columns.span(*instruction_id),
        };
        lower_instruction(lowering, &instruction)?;
    }
    crate::dominated_facts::leave_block(lowering, identifier);
    Ok(())
}

fn entry_block(lowering: &Lowering<'_, '_>) -> Result<cranelift_codegen::ir::Block, CodegenError> {
    lowering
        .function
        .blocks
        .first()
        .and_then(|block| lowering.blocks.get(&block.identifier).copied())
        .ok_or(CodegenError::InvalidModule("function without blocks"))
}

type InitialInputs<'program> = (
    &'program mut FaultTable,
    cranelift_codegen::ir::Value,
    HashMap<pseudolearn_ir::ValueId, IrType>,
);

fn initial_state<'func, 'program>(
    builder: FunctionBuilder<'func>,
    function: &'program Function,
    environment: &'program FunctionEnvironment<'program>,
    (faults, context, types): InitialInputs<'program>,
) -> Lowering<'func, 'program> {
    let origins = &environment.module.origins.entries;
    let roots = live_roots(function, &types, environment.parameter_roots, origins);
    Lowering {
        builder,
        environment,
        function,
        faults,
        context,
        cell_frame: None,
        fault_lexemes: crate::fault_lexeme::collect(function, environment.module),
        values: HashMap::new(),
        blocks: HashMap::new(),
        cold_blocks: Vec::new(),
        propagate_block: None,
        types,
        defined_values: crate::defined_producers::collect(function),
        definitions: HashMap::new(),
        live_roots: roots,
        scope: crate::dominated_facts::Scope::for_function(function),
        variables: None,
        flag_variables: HashMap::new(),
        cell_frame_variable: None,
        statement_budget: None,
        transport_cells: HashMap::new(),
        loop_cells: HashMap::new(),
        buffer_cells: crate::transport_cells::buffer_cell_values(function),
        buffer_cell_slots: HashMap::new(),
        snapshot_cells: crate::snapshot_cells::release_points(function),
        unwinding: None,
    }
}
