#![forbid(unsafe_code)]

use pseudolearn_ir::{Function, Operand, Operation, ValueId};
use std::collections::HashSet;

pub(crate) fn collect(function: &Function) -> HashSet<ValueId> {
    let mut defined = initial_defined(function);
    loop {
        let previous = defined.len();
        mark_defined_instructions(function, &mut defined);
        prune_undefined_block_parameters(function, &mut defined);
        if defined.len() == previous {
            return defined;
        }
    }
}

fn initial_defined(function: &Function) -> HashSet<ValueId> {
    let mut defined = HashSet::new();
    for block in &function.blocks {
        for (identifier, _) in &block.parameters {
            defined.insert(*identifier);
        }
    }
    defined
}

fn mark_defined_instructions(function: &Function, defined: &mut HashSet<ValueId>) {
    for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
        let operation = function.columns.operation(*instruction);
        let proven = operation.is_some_and(produces_defined)
            || operation == Some(Operation::ConstF64)
                && matches!(
                    function.columns.operands(*instruction),
                    [Operand::LiteralF64(number)] if !number.is_nan()
                )
            || operation == Some(Operation::ValueRequire)
                && matches!(
                    function.columns.operands(*instruction).first(),
                    Some(Operand::Value(value)) if defined.contains(value)
                );
        if proven && let Some(result) = function.columns.result(*instruction) {
            defined.insert(result);
        }
    }
}

fn prune_undefined_block_parameters(function: &Function, defined: &mut HashSet<ValueId>) {
    for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
        for operand in function.columns.operands(*instruction) {
            prune_operand_target(function, operand, defined);
        }
    }
}

fn prune_operand_target(function: &Function, operand: &Operand, defined: &mut HashSet<ValueId>) {
    let Operand::BlockTarget {
        target_block,
        arguments,
    } = operand
    else {
        return;
    };
    let Some(target) = function.block(*target_block) else {
        return;
    };
    for ((parameter, _), argument) in target.parameters.iter().zip(arguments) {
        if !defined.contains(argument) {
            defined.remove(parameter);
        }
    }
}

fn produces_defined(operation: Operation) -> bool {
    produces_defined_scalar(operation) || produces_defined_library(operation)
}

fn produces_defined_scalar(operation: Operation) -> bool {
    matches!(
        operation,
        Operation::ConstI64
            | Operation::ConstBool
            | Operation::ConstChar
            | Operation::ConstStr
            | Operation::IntAdd
            | Operation::IntSub
            | Operation::IntMul
            | Operation::IntDiv
            | Operation::IntMod
            | Operation::IntNeg
            | Operation::IntPow
            | Operation::IntMin
            | Operation::IntMax
            | Operation::IntToReal
            | Operation::RealAdd
            | Operation::RealSub
            | Operation::RealMul
            | Operation::RealDiv
            | Operation::RealNeg
            | Operation::RealPow
            | Operation::RealTrunc
            | Operation::RealRound
            | Operation::RealFloor
            | Operation::RealCeil
            | Operation::RealMin
            | Operation::RealMax
            | Operation::BoolNot
            | Operation::IntCmp
            | Operation::RealCmp
            | Operation::BoolCmp
            | Operation::CharCmp
            | Operation::RefCmp
    )
}

fn produces_defined_library(operation: Operation) -> bool {
    matches!(
        operation,
        Operation::TextLength
            | Operation::TextConcat
            | Operation::TextFormat
            | Operation::TextCmp
            | Operation::CollectionLength
            | Operation::CollectionVersion
            | Operation::CollectionLookup
            | Operation::MathSqrt
            | Operation::MathAbs
            | Operation::MathSin
            | Operation::MathCos
            | Operation::MathTan
            | Operation::MathAsin
            | Operation::MathAcos
            | Operation::MathAtan
            | Operation::MathAtan2
            | Operation::MathLn
            | Operation::MathExp
            | Operation::MathLog2
            | Operation::MathLog10
            | Operation::HostRandom
            | Operation::HostRandomBelow
            | Operation::HostRandomBetween
            | Operation::ArrayNew
            | Operation::ObjectNew
            | Operation::ObjectCopy
    )
}

#[cfg(test)]
#[path = "defined_producers_tests.rs"]
mod defined_producers_tests;
