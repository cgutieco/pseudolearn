use pseudolearn_bytecode::root_liveness::analyze_slots;
use pseudolearn_bytecode::{
    BasicBlock, BytecodeError, BytecodeOperand, CodeVariant, Instruction, Opcode, Register,
    RegisterClass,
};
use pseudolearn_ir::BlockId;
use std::collections::{BTreeMap, BTreeSet};

fn reference(index: u16) -> Register {
    Register {
        class: RegisterClass::Reference,
        index,
    }
}

fn instruction(opcode: Opcode, operands: Vec<BytecodeOperand>) -> Instruction {
    Instruction {
        opcode,
        destination: None,
        operands,
        span: None,
        return_point: None,
    }
}

fn block(identifier: u32, start_pc: u32) -> BasicBlock {
    BasicBlock {
        identifier: BlockId(identifier),
        start_pc,
        parameters: Vec::new(),
        mass: 0,
        event_mass: 0,
    }
}

fn variant(first: Opcode, target: u32) -> CodeVariant {
    let edge = BytecodeOperand::BlockTarget {
        target: BlockId(target),
        arguments: Vec::new(),
    };
    let returning = |index| {
        instruction(
            Opcode::Return,
            vec![BytecodeOperand::Register(reference(index))],
        )
    };
    CodeVariant {
        instructions: vec![instruction(first, vec![edge]), returning(1), returning(2)],
        used_length: 3,
        blocks: vec![block(0, 0), block(1, 2)],
        superinstructions: BTreeMap::new(),
        roots: BTreeMap::new(),
        definitions: BTreeMap::new(),
    }
}

#[test]
fn cleanup_check_keeps_both_the_landing_and_the_fall_through_alive() {
    let live = analyze_slots(
        &variant(Opcode::TaskCleanupCheck, 1),
        RegisterClass::Reference,
    );
    assert_eq!(
        live.ok().and_then(|live| live.first().cloned()),
        Some(BTreeSet::from([1, 2]))
    );
}

#[test]
fn an_ordinary_jump_does_not_fall_through() {
    let live = analyze_slots(&variant(Opcode::Jump, 1), RegisterClass::Reference);
    assert_eq!(
        live.ok().and_then(|live| live.first().cloned()),
        Some(BTreeSet::from([2]))
    );
}

#[test]
fn cleanup_check_to_a_missing_block_is_rejected() {
    let live = analyze_slots(
        &variant(Opcode::TaskCleanupCheck, 9),
        RegisterClass::Reference,
    );
    assert_eq!(live, Err(BytecodeError::MissingBlock));
}

#[test]
fn scalar_slots_ignore_reference_registers() {
    let live = analyze_slots(&variant(Opcode::TaskCleanupCheck, 1), RegisterClass::Scalar);
    assert_eq!(
        live.ok().and_then(|live| live.first().cloned()),
        Some(BTreeSet::new())
    );
}
