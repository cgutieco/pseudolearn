#![forbid(unsafe_code)]

use crate::abi_signatures::Entry;
use crate::error::CodegenError;
use crate::lowering::{Instruction, Lowering, value_of};
use crate::runtime_calls::{RuntimeCall, call_runtime};
use cranelift_codegen::ir::InstBuilder;
use pseudolearn_ir::{Function, InstructionId, Operand, Operation, ValueId};
use std::collections::HashMap;

type UseCounts = HashMap<ValueId, usize>;

pub(crate) fn release_points(function: &Function) -> HashMap<InstructionId, ValueId> {
    let uses = use_counts(function);
    function
        .blocks
        .iter()
        .flat_map(|block| {
            (0..block.instructions.len())
                .filter_map(|position| {
                    release_point(function, (&block.instructions, position), &uses)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

pub(crate) fn release_after(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let Some(first) = lowering
        .snapshot_cells
        .get(&instruction.identifier)
        .copied()
    else {
        return Ok(());
    };
    let cell = value_of(lowering, first)
        .ok_or(CodegenError::InvalidModule("snapshot cell is not defined"))?;
    let base = lowering.builder.ins().iadd_imm_s(cell, -1);
    call_runtime(
        lowering,
        &RuntimeCall {
            target: Entry::CellRelease,
            code_name: "internalFault",
            span: instruction.span,
            operands: &[base],
        },
    )?;
    Ok(())
}

fn release_point(
    function: &Function,
    (instructions, position): (&[InstructionId], usize),
    uses: &UseCounts,
) -> Option<(InstructionId, ValueId)> {
    let copy = *instructions.get(position)?;
    if function.columns.operation(copy) != Some(Operation::SnapshotCopy) {
        return None;
    }
    let mut destinations = destinations(function, copy)?;
    let created = instructions.get(position.checked_sub(destinations.len())?..position)?;
    let after = position.checked_add(1)?;
    let loaded = instructions.get(after..after.checked_add(destinations.len())?)?;
    destinations.sort_unstable();
    let only_read_once = destinations.iter().all(|cell| uses.get(cell) == Some(&2));
    let matches = only_read_once
        && cells_of(function, created, Operation::CellLocal, created_cell) == destinations
        && cells_of(function, loaded, Operation::CellLoad, loaded_cell) == destinations;
    let first = function.columns.result(*created.first()?)?;
    matches.then_some((*loaded.last()?, first))
}

fn destinations(function: &Function, copy: InstructionId) -> Option<Vec<ValueId>> {
    let operands = function.columns.operands(copy);
    let Some(Operand::LiteralI64(count)) = operands.first() else {
        return None;
    };
    let count = usize::try_from(*count).ok().filter(|count| *count > 0)?;
    let start = count.checked_add(1)?;
    operands
        .get(start..start.checked_add(count)?)?
        .iter()
        .map(|operand| match operand {
            Operand::Value(cell) => Some(*cell),
            _ => None,
        })
        .collect()
}

fn cells_of(
    function: &Function,
    instructions: &[InstructionId],
    expected: Operation,
    cell: fn(&Function, InstructionId) -> Option<ValueId>,
) -> Vec<ValueId> {
    let mut cells: Vec<ValueId> = instructions
        .iter()
        .filter(|instruction| function.columns.operation(**instruction) == Some(expected))
        .filter_map(|instruction| cell(function, *instruction))
        .collect();
    cells.sort_unstable();
    cells
}

fn created_cell(function: &Function, instruction: InstructionId) -> Option<ValueId> {
    function.columns.result(instruction)
}

fn loaded_cell(function: &Function, instruction: InstructionId) -> Option<ValueId> {
    match function.columns.operands(instruction).first() {
        Some(Operand::Value(cell)) => Some(*cell),
        _ => None,
    }
}

fn use_counts(function: &Function) -> UseCounts {
    let mut uses = UseCounts::new();
    let instructions = function
        .blocks
        .iter()
        .flat_map(|block| block.instructions.iter().copied());
    for instruction in instructions {
        for operand in function.columns.operands(instruction) {
            for value in used_values(operand) {
                let count = uses.entry(value).or_default();
                *count = count.saturating_add(1);
            }
        }
    }
    uses
}

fn used_values(operand: &Operand) -> Vec<ValueId> {
    match operand {
        Operand::Value(value) => vec![*value],
        Operand::BlockTarget { arguments, .. } | Operand::FunctionTarget { arguments, .. } => {
            arguments.clone()
        }
        _ => Vec::new(),
    }
}
