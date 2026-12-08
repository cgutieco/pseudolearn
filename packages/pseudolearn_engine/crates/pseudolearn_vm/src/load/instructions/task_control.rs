#![forbid(unsafe_code)]

use pseudolearn_bytecode::{Instruction, Opcode, RegisterClass};

use super::super::operands::first_register;
use super::DecodeContext;
use super::{LoadedFunction, invalid_bytecode};
use crate::VmTrap;
use crate::dispatch::{Op, TaskOp};

pub(super) fn decode(
    context: &DecodeContext<'_>,
    loaded: &mut LoadedFunction,
    instruction: &Instruction,
) -> Result<Op, VmTrap> {
    match instruction.opcode {
        Opcode::TaskScopeOpen => decode_scope_open(instruction),
        Opcode::TaskSpawn => decode_task_spawn(context, loaded, instruction),
        Opcode::TaskAwait => decode_task_await(instruction),
        Opcode::TaskScopeJoin => decode_scope_join(instruction),
        Opcode::TaskYieldCheck => decode_yield_check(context, instruction),
        _ => Err(invalid_bytecode()),
    }
}

fn decode_scope_open(instruction: &Instruction) -> Result<Op, VmTrap> {
    let Some(destination) = instruction.destination else {
        return Err(invalid_bytecode());
    };
    if destination.class != RegisterClass::Scalar || !instruction.operands.is_empty() {
        return Err(invalid_bytecode());
    }
    Ok(Op::Task(TaskOp::ScopeOpen {
        destination: destination.index,
    }))
}

fn decode_task_spawn(
    context: &DecodeContext<'_>,
    loaded: &mut LoadedFunction,
    instruction: &Instruction,
) -> Result<Op, VmTrap> {
    let scope = first_register(instruction)?;
    if scope.class != RegisterClass::Scalar {
        return Err(invalid_bytecode());
    }
    let Op::Call { site } = super::control::decode_call(context, loaded, instruction)? else {
        return Err(invalid_bytecode());
    };
    Ok(Op::Task(TaskOp::Spawn {
        scope: scope.index,
        site,
    }))
}

fn decode_task_await(instruction: &Instruction) -> Result<Op, VmTrap> {
    let task = first_register(instruction)?;
    let destination = instruction.destination.ok_or_else(invalid_bytecode)?;
    if task.class != RegisterClass::Scalar || instruction.operands.len() != 2 {
        return Err(invalid_bytecode());
    }
    let aggregate = matches!(
        instruction.operands.get(1),
        Some(pseudolearn_bytecode::BytecodeOperand::Type(
            pseudolearn_bytecode::ValueType::Unit
        ))
    );
    Ok(Op::Task(TaskOp::Await {
        aggregate,
        task: task.index,
        destination,
    }))
}

fn decode_scope_join(instruction: &Instruction) -> Result<Op, VmTrap> {
    let scope = first_register(instruction)?;
    if scope.class != RegisterClass::Scalar || instruction.operands.len() != 1 {
        return Err(invalid_bytecode());
    }
    Ok(Op::Task(TaskOp::ScopeJoin { scope: scope.index }))
}

fn decode_yield_check(
    context: &DecodeContext<'_>,
    instruction: &Instruction,
) -> Result<Op, VmTrap> {
    if instruction.operands.is_empty() && instruction.destination.is_none() {
        if context.uses_task_runtime {
            Ok(Op::Task(TaskOp::YieldCheck))
        } else {
            Ok(Op::ElidedYield)
        }
    } else {
        Err(invalid_bytecode())
    }
}
