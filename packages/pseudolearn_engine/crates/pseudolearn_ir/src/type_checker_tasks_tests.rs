use crate::identities::ValueId;
use crate::model::Module;
use crate::operand::Operand;
use crate::operation::Operation;
use crate::type_checker::check_instruction_types;
use crate::types::IrType;

#[test]
fn accepts_well_typed_task_scope_and_result_operations() {
    let module = Module::new("task_module".to_owned(), "es".to_owned());
    let type_of = |value| (value == ValueId(0)).then_some(IrType::I64);
    assert_eq!(
        check_instruction_types(Operation::TaskScopeOpen, &[], type_of, &module),
        Ok(Some(IrType::I64))
    );
    assert_eq!(
        check_instruction_types(
            Operation::TaskSpawn,
            &[
                Operand::Value(ValueId(0)),
                Operand::FunctionTarget {
                    function_name: "@worker".to_owned(),
                    arguments: Vec::new(),
                },
            ],
            type_of,
            &module,
        ),
        Ok(Some(IrType::I64))
    );
    assert_eq!(
        check_instruction_types(
            Operation::TaskAwait,
            &[Operand::Value(ValueId(0)), Operand::Type(IrType::Str)],
            type_of,
            &module,
        ),
        Ok(Some(IrType::Str))
    );
    assert_eq!(
        check_instruction_types(
            Operation::TaskScopeJoin,
            &[Operand::Value(ValueId(0))],
            type_of,
            &module,
        ),
        Ok(Some(IrType::Unit))
    );
    assert_eq!(
        check_instruction_types(Operation::TaskYieldCheck, &[], type_of, &module),
        Ok(None)
    );
}

#[test]
fn rejects_invalid_task_handles_and_incomplete_task_operations() {
    let module = Module::new("task_module".to_owned(), "es".to_owned());
    let type_of = |value| (value == ValueId(0)).then_some(IrType::Str);
    assert!(
        check_instruction_types(
            Operation::TaskSpawn,
            &[
                Operand::Value(ValueId(0)),
                Operand::FunctionTarget {
                    function_name: "@worker".to_owned(),
                    arguments: Vec::new(),
                },
            ],
            type_of,
            &module,
        )
        .is_err()
    );
    assert!(
        check_instruction_types(
            Operation::TaskAwait,
            &[Operand::Value(ValueId(0)), Operand::Type(IrType::Unit)],
            type_of,
            &module,
        )
        .is_err()
    );
    assert!(
        check_instruction_types(
            Operation::TaskScopeJoin,
            &[Operand::Value(ValueId(0))],
            type_of,
            &module,
        )
        .is_err()
    );
    assert!(
        check_instruction_types(
            Operation::TaskYieldCheck,
            &[Operand::LiteralI64(0)],
            type_of,
            &module,
        )
        .is_err()
    );
}

fn cleanup_check(
    operands: &[Operand],
) -> Result<Option<IrType>, crate::type_checker_helpers::TypeError> {
    let module = Module::new("task_module".to_owned(), "es".to_owned());
    let type_of = |value| (value == ValueId(0)).then_some(IrType::I64);
    check_instruction_types(Operation::TaskCleanupCheck, operands, type_of, &module)
}

#[test]
fn cleanup_check_accepts_a_single_landing_without_arguments() {
    let landing = Operand::BlockTarget {
        target_block: crate::identities::BlockId(1),
        arguments: Vec::new(),
    };
    assert_eq!(cleanup_check(&[landing]), Ok(Some(IrType::Unit)));
}

#[test]
fn cleanup_check_rejects_arguments_values_and_missing_landings() {
    let with_arguments = Operand::BlockTarget {
        target_block: crate::identities::BlockId(1),
        arguments: vec![ValueId(0)],
    };
    assert!(cleanup_check(&[with_arguments]).is_err());
    assert!(cleanup_check(&[Operand::Value(ValueId(0))]).is_err());
    assert!(cleanup_check(&[]).is_err());
}
