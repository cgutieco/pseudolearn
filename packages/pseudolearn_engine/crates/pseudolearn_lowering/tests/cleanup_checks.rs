#![forbid(unsafe_code)]

use pseudolearn_ir::{Function, InstructionId, Module, Operand, Operation, verify_module};
use pseudolearn_lowering::lower_module;
use pseudolearn_semantic::expression_model::{HirExpression, Literal};
use pseudolearn_semantic::hir::{FunctionKind, HirFunction, HirModule};
use pseudolearn_semantic::identities::{ExpressionId, StatementId};
use pseudolearn_semantic::statement_model::HirStatement;
use pseudolearn_semantic::types::Type;
use pseudolearn_source::{SourceText, Span};

const LOOPING_DEFER: StatementId = StatementId(2);
const SCOPE_WITH_LOOPING_DEFER: StatementId = StatementId(3);
const RETURN: StatementId = StatementId(4);
const LATER_WHILE: StatementId = StatementId(5);

fn statements() -> Vec<HirStatement> {
    let spin = || HirStatement::While {
        condition: ExpressionId(1),
        body: vec![StatementId(0)],
    };
    vec![
        HirStatement::Write {
            values: vec![ExpressionId(0)],
            newline: true,
        },
        spin(),
        HirStatement::Defer(vec![StatementId(1)]),
        HirStatement::Conditional {
            condition: ExpressionId(1),
            affirmative: vec![LOOPING_DEFER],
            negative: Vec::new(),
        },
        HirStatement::Return(None),
        spin(),
    ]
}

fn lowered(body: Vec<StatementId>) -> Result<Module, String> {
    let mut module = HirModule::default();
    let integer = module.types.intern(Type::Integer);
    let boolean = module.types.intern(Type::Boolean);
    let unit = module.types.intern(Type::Unit);
    for (expression, kind) in [
        (HirExpression::Literal(Literal::Integer(1)), integer),
        (HirExpression::Literal(Literal::Boolean(true)), boolean),
    ] {
        module.expressions.kinds.push(expression);
        module.expressions.types.push(kind);
        module.expressions.spans.push(Span::new(0, 1));
    }
    module.statements.kinds = statements();
    module.statements.spans = vec![Span::new(0, 1); module.statements.kinds.len()];
    module.functions.push(HirFunction {
        kind: FunctionKind::Procedure,
        name: "spin".to_owned(),
        owner: None,
        parameters: Vec::new(),
        result: unit,
        body,
        span: Span::new(0, 1),
        closing_span: Span::new(0, 1),
        syntax: 0,
        private: false,
        suspendible: true,
    });
    let source = SourceText::new("x".to_owned());
    let lowered = lower_module(&module, &source).map_err(|error| format!("{error:?}"))?;
    verify_module(&lowered).map_err(|error| format!("{error:?}"))?;
    Ok(lowered)
}

fn spin(module: &Module) -> Result<&Function, String> {
    module
        .functions
        .first()
        .ok_or_else(|| "missing function".to_owned())
}

fn instructions_of(function: &Function, operation: Operation) -> Vec<InstructionId> {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .copied()
        .filter(|instruction| function.columns.operation(*instruction) == Some(operation))
        .collect()
}

fn landing_of(function: &Function, instruction: InstructionId) -> Vec<Operation> {
    let target = function
        .columns
        .operands(instruction)
        .iter()
        .find_map(|operand| match operand {
            Operand::BlockTarget { target_block, .. } => function.block(*target_block),
            _ => None,
        });
    target
        .map(|block| {
            block
                .instructions
                .iter()
                .filter_map(|instruction| function.columns.operation(*instruction))
                .collect()
        })
        .unwrap_or_default()
}

fn in_place_landings_repeat_their_bridge_jump(function: &Function) -> usize {
    let mut matching: usize = 0;
    for block in &function.blocks {
        let [point, check, jump] = block.instructions.as_slice() else {
            continue;
        };
        let operation = |instruction: &InstructionId| function.columns.operation(*instruction);
        if operation(point) != Some(Operation::TaskCancelPoint)
            || operation(check) != Some(Operation::TaskYieldCheck)
        {
            continue;
        }
        let Some(Operand::BlockTarget { target_block, .. }) =
            function.columns.operands(*point).first()
        else {
            continue;
        };
        let landing = function.block(*target_block);
        let repeated = landing.and_then(|landing| match landing.instructions.as_slice() {
            [only] => Some(function.columns.operands(*only) == function.columns.operands(*jump)),
            _ => None,
        });
        matching = matching.saturating_add(usize::from(repeated == Some(true)));
    }
    matching
}

#[test]
fn a_loop_inside_a_cleanup_closed_by_its_block_lands_in_place_and_checks_afterwards()
-> Result<(), String> {
    let module = lowered(vec![SCOPE_WITH_LOOPING_DEFER])?;
    let function = spin(&module)?;
    assert_eq!(in_place_landings_repeat_their_bridge_jump(function), 1);
    let checks = instructions_of(function, Operation::TaskCleanupCheck);
    assert_eq!(checks.len(), 1);
    let landing = checks
        .first()
        .map(|check| landing_of(function, *check))
        .unwrap_or_default();
    assert_eq!(landing.last(), Some(&Operation::Return));
    Ok(())
}

#[test]
fn a_cleanup_run_by_return_lands_in_place_without_a_check() -> Result<(), String> {
    let module = lowered(vec![LOOPING_DEFER, RETURN])?;
    let function = spin(&module)?;
    assert_eq!(in_place_landings_repeat_their_bridge_jump(function), 1);
    assert!(instructions_of(function, Operation::TaskCleanupCheck).is_empty());
    Ok(())
}

#[test]
fn loops_inside_a_cancellation_landing_never_register_a_point() -> Result<(), String> {
    let module = lowered(vec![LOOPING_DEFER, LATER_WHILE])?;
    let function = spin(&module)?;
    let yields = instructions_of(function, Operation::TaskYieldCheck).len();
    let points = instructions_of(function, Operation::TaskCancelPoint).len();
    assert_eq!((yields, points), (2, 2));
    assert_eq!(in_place_landings_repeat_their_bridge_jump(function), 1);
    assert!(instructions_of(function, Operation::TaskCleanupCheck).is_empty());
    Ok(())
}

#[test]
fn a_unit_without_cleanups_has_no_checks_or_points() -> Result<(), String> {
    let module = lowered(vec![LATER_WHILE])?;
    let function = spin(&module)?;
    assert!(instructions_of(function, Operation::TaskCancelPoint).is_empty());
    assert!(instructions_of(function, Operation::TaskCleanupCheck).is_empty());
    Ok(())
}

#[test]
fn an_empty_body_lowers_without_checks() -> Result<(), String> {
    let module = lowered(Vec::new())?;
    let function = spin(&module)?;
    assert!(instructions_of(function, Operation::TaskCleanupCheck).is_empty());
    Ok(())
}
