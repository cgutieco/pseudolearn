#![forbid(unsafe_code)]

use pseudolearn_ir::{Function, Module, Operand, Operation, verify_module};
use pseudolearn_lowering::lower_module;
use pseudolearn_semantic::expression_model::{HirExpression, Literal};
use pseudolearn_semantic::hir::{FunctionKind, HirFunction, HirModule};
use pseudolearn_semantic::identities::{ExpressionId, StatementId};
use pseudolearn_semantic::statement_model::HirStatement;
use pseudolearn_semantic::types::Type;
use pseudolearn_source::{SourceText, Span};

const WRITE_CLEANUP: StatementId = StatementId(0);
const WRITE_ITERATION: StatementId = StatementId(1);
const DEFER: StatementId = StatementId(2);
const WHILE: StatementId = StatementId(3);
const REPEAT: StatementId = StatementId(4);
const GUARDED_SCOPE: StatementId = StatementId(5);
const LATER_WHILE: StatementId = StatementId(6);

struct Shape {
    kind: FunctionKind,
    suspendible: bool,
    body: Vec<StatementId>,
}

fn module_with(shape: Shape) -> HirModule {
    let mut module = HirModule::default();
    let integer = module.types.intern(Type::Integer);
    let boolean = module.types.intern(Type::Boolean);
    let unit = module.types.intern(Type::Unit);
    let expressions = [
        (HirExpression::Literal(Literal::Integer(1)), integer),
        (HirExpression::Literal(Literal::Boolean(true)), boolean),
        (HirExpression::Literal(Literal::Boolean(false)), boolean),
    ];
    for (expression, kind) in expressions {
        module.expressions.kinds.push(expression);
        module.expressions.types.push(kind);
        module.expressions.spans.push(Span::new(0, 1));
    }
    let write = HirStatement::Write {
        values: vec![ExpressionId(0)],
        newline: true,
    };
    module.statements.kinds = vec![
        write.clone(),
        write,
        HirStatement::Defer(vec![WRITE_CLEANUP]),
        HirStatement::While {
            condition: ExpressionId(1),
            body: vec![WRITE_ITERATION],
        },
        HirStatement::Repeat {
            body: vec![WRITE_ITERATION],
            condition: ExpressionId(2),
        },
        HirStatement::Conditional {
            condition: ExpressionId(1),
            affirmative: vec![DEFER, WHILE],
            negative: Vec::new(),
        },
        HirStatement::While {
            condition: ExpressionId(1),
            body: vec![WRITE_ITERATION],
        },
    ];
    module.statements.spans = vec![Span::new(0, 1); 7];
    module.functions.push(HirFunction {
        kind: shape.kind,
        name: "spin".to_owned(),
        owner: None,
        parameters: Vec::new(),
        result: unit,
        body: shape.body,
        span: Span::new(0, 1),
        closing_span: Span::new(0, 1),
        syntax: 0,
        private: false,
        suspendible: shape.suspendible,
    });
    module
}

fn lowered(shape: Shape) -> Result<Module, String> {
    let module = module_with(shape);
    let source = SourceText::new("x".to_owned());
    let lowered = lower_module(&module, &source).map_err(|error| format!("{error:?}"))?;
    verify_module(&lowered).map_err(|error| format!("{error:?}"))?;
    Ok(lowered)
}

fn operations(function: &Function) -> Vec<Vec<Operation>> {
    function
        .blocks
        .iter()
        .map(|block| {
            block
                .instructions
                .iter()
                .filter_map(|instruction| function.columns.operation(*instruction))
                .collect()
        })
        .collect()
}

fn bridges(module: &Module) -> Vec<Vec<Operation>> {
    module
        .functions
        .iter()
        .flat_map(operations)
        .filter(|block| block.contains(&Operation::TaskYieldCheck))
        .collect()
}

fn landing_returns(module: &Module) -> bool {
    module.functions.iter().all(|function| {
        function.blocks.iter().all(|block| {
            block.instructions.iter().all(|instruction| {
                function.columns.operation(*instruction) != Some(Operation::TaskCancelPoint)
                    || function
                        .columns
                        .operands(*instruction)
                        .iter()
                        .all(|operand| {
                            let Operand::BlockTarget { target_block, .. } = operand else {
                                return false;
                            };
                            function.block(*target_block).is_some_and(|landing| {
                                landing.instructions.last().is_some_and(|last| {
                                    function.columns.operation(*last) == Some(Operation::Return)
                                })
                            })
                        })
            })
        })
    })
}

const GUARDED: [Operation; 3] = [
    Operation::TaskCancelPoint,
    Operation::TaskYieldCheck,
    Operation::Jump,
];
const PLAIN: [Operation; 2] = [Operation::TaskYieldCheck, Operation::Jump];

#[test]
fn a_cancellable_loop_with_pending_cleanup_registers_its_landing_before_yielding() {
    let shape = Shape {
        kind: FunctionKind::Procedure,
        suspendible: true,
        body: vec![DEFER, WHILE, REPEAT],
    };
    let module = lowered(shape);
    assert_eq!(module.as_ref().map(bridges), Ok(vec![GUARDED.to_vec(); 2]));
    assert_eq!(module.as_ref().map(landing_returns), Ok(true));
}

#[test]
fn a_cancellable_loop_without_cleanup_keeps_the_plain_yield() {
    let shape = Shape {
        kind: FunctionKind::Procedure,
        suspendible: true,
        body: vec![WHILE, REPEAT],
    };
    assert_eq!(
        lowered(shape).map(|module| bridges(&module)),
        Ok(vec![PLAIN.to_vec(); 2])
    );
}

#[test]
fn a_cleanup_declared_inside_the_loop_body_does_not_need_a_landing() {
    let mut module = module_with(Shape {
        kind: FunctionKind::Procedure,
        suspendible: true,
        body: vec![WHILE],
    });
    if let Some(loop_statement) = module.statements.kinds.get_mut(3) {
        *loop_statement = HirStatement::While {
            condition: ExpressionId(1),
            body: vec![DEFER, WRITE_ITERATION],
        };
    }
    let source = SourceText::new("x".to_owned());
    let lowered = lower_module(&module, &source).map_err(|error| format!("{error:?}"));
    assert_eq!(
        lowered.map(|module| bridges(&module)),
        Ok(vec![PLAIN.to_vec()])
    );
}

#[test]
fn the_main_unit_is_never_cancelled_and_keeps_the_plain_yield() {
    let shape = Shape {
        kind: FunctionKind::Main,
        suspendible: true,
        body: vec![DEFER, WHILE],
    };
    assert_eq!(
        lowered(shape).map(|module| bridges(&module)),
        Ok(vec![PLAIN.to_vec()])
    );
}

#[test]
fn a_unit_that_cannot_suspend_has_no_yield_points() {
    let shape = Shape {
        kind: FunctionKind::Procedure,
        suspendible: false,
        body: vec![DEFER, WHILE],
    };
    assert_eq!(
        lowered(shape).map(|module| bridges(&module)),
        Ok(Vec::new())
    );
}

fn landing_operations(module: &Module) -> Vec<Vec<Operation>> {
    module
        .functions
        .iter()
        .flat_map(|function| {
            function
                .blocks
                .iter()
                .flat_map(|block| &block.instructions)
                .filter(|instruction| {
                    function.columns.operation(**instruction) == Some(Operation::TaskCancelPoint)
                })
                .flat_map(|instruction| function.columns.operands(*instruction))
                .filter_map(|operand| match operand {
                    Operand::BlockTarget { target_block, .. } => function.block(*target_block),
                    _ => None,
                })
                .map(|landing| {
                    landing
                        .instructions
                        .iter()
                        .filter_map(|instruction| function.columns.operation(*instruction))
                        .collect()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn a_loop_after_a_closed_cleanup_scope_registers_an_empty_landing() {
    let shape = Shape {
        kind: FunctionKind::Procedure,
        suspendible: true,
        body: vec![GUARDED_SCOPE, LATER_WHILE],
    };
    let module = lowered(shape);
    assert_eq!(module.as_ref().map(bridges), Ok(vec![GUARDED.to_vec(); 2]));
    let landings = module.as_ref().map(landing_operations);
    assert_eq!(
        landings
            .as_ref()
            .map(|landings| landings.contains(&vec![Operation::Return])),
        Ok(true)
    );
    assert_eq!(landings.map(|landings| landings.len()), Ok(2));
}

#[test]
fn the_main_unit_never_registers_an_empty_landing() {
    let shape = Shape {
        kind: FunctionKind::Main,
        suspendible: true,
        body: vec![GUARDED_SCOPE, LATER_WHILE],
    };
    assert_eq!(
        lowered(shape).map(|module| bridges(&module)),
        Ok(vec![PLAIN.to_vec(); 2])
    );
}
