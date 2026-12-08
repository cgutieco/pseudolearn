use pseudolearn_bytecode::{
    BytecodeOperand, Instruction, Opcode, Register, RegisterClass, ValueType, compile_text,
};

use super::super::super::definedness::Definedness;
use super::super::DecodeContext;
use super::effect_site;

#[test]
fn effect_site_resolves_known_operation_and_rejects_unknown_at_load() -> Result<(), String> {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n";
    let bytecode = compile_text(source).map_err(|error| format!("{error:?}"))?;
    let module = bytecode.module();
    let function = module.functions.first().ok_or("missing main")?;
    let definedness = Definedness::analyze(function);
    let context = DecodeContext {
        module,
        function,
        definedness: &definedness,
        literals: &[],
        uses_task_runtime: false,
    };

    let descriptor = pseudolearn_runtime::effect_operation("clock_now").ok_or("missing")?;
    let cell_count = descriptor
        .parameters
        .len()
        .saturating_add(descriptor.result_cell_count());
    let mut operands = vec![
        BytecodeOperand::Register(Register {
            class: RegisterClass::Reference,
            index: 0,
        }),
        BytecodeOperand::Identifier("clock_now".to_owned()),
        BytecodeOperand::Type(ValueType::I64),
        BytecodeOperand::Identifier("n1".to_owned()),
    ];
    for index in 0..cell_count {
        operands.push(BytecodeOperand::Register(Register {
            class: RegisterClass::Reference,
            index: u16::try_from(index).unwrap_or(0),
        }));
    }
    let known = Instruction {
        opcode: Opcode::EffectCall,
        destination: Some(Register {
            class: RegisterClass::Scalar,
            index: 0,
        }),
        operands,
        span: None,
        return_point: None,
    };
    let resolved = effect_site(&context, &known).map_err(|trap| trap.code.to_owned())?;
    assert_eq!(resolved.operation.identity, "clock_now");

    let unknown = Instruction {
        operands: vec![
            BytecodeOperand::Register(Register {
                class: RegisterClass::Reference,
                index: 0,
            }),
            BytecodeOperand::Identifier("unknown_operation".to_owned()),
            BytecodeOperand::Type(ValueType::I64),
            BytecodeOperand::Identifier("n1".to_owned()),
        ],
        ..known
    };
    let failure = effect_site(&context, &unknown);
    assert!(failure.is_err_and(|trap| trap.code == "internalFault"));
    Ok(())
}
