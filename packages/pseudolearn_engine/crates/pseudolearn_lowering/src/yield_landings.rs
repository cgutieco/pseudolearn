use crate::builder::FunctionBuilder;
use crate::environment::VariableEnvironment;
use crate::expressions::ExpressionContext;
use crate::statement_context::StatementContext;
use crate::yield_landing_kind::YieldLanding;
use pseudolearn_ir::{BlockId, IrSpan, Operand, Operation, ValueId};

pub(crate) type LoopBack = (BlockId, Vec<ValueId>, Option<IrSpan>);

pub(crate) fn jump_back(
    context: &ExpressionContext<'_>,
    environment: &VariableEnvironment,
    builder: &mut FunctionBuilder,
    (header, arguments, span): LoopBack,
) {
    register(context, environment, builder, span);
    builder.emit_void(
        Operation::Jump,
        vec![Operand::BlockTarget {
            target_block: header,
            arguments,
        }],
        None,
    );
}

pub(crate) fn jump_back_within(context: &mut StatementContext<'_, '_>, back: LoopBack) {
    jump_back(
        context.expression_context,
        context.environment,
        context.builder,
        back,
    );
}

pub(crate) fn register(
    context: &ExpressionContext<'_>,
    environment: &VariableEnvironment,
    builder: &mut FunctionBuilder,
    span: Option<IrSpan>,
) {
    let Some(kind) = classify(builder) else {
        return;
    };
    let Some(source) = builder.current_block else {
        return;
    };
    let landing = match kind {
        Need::Cleanup => {
            let landing = builder.create_block();
            crate::suspension_points::emit_cleanup_landing(
                context,
                environment,
                builder,
                (landing, span),
            );
            builder.current_block = Some(source);
            YieldLanding::Cleanup(landing)
        }
        Need::InPlace => {
            builder.cleanup.in_place_pending = true;
            YieldLanding::InPlace
        }
        Need::Empty => YieldLanding::Empty,
    };
    builder.yield_landings.insert(source, landing);
}

enum Need {
    Cleanup,
    InPlace,
    Empty,
}

fn classify(builder: &FunctionBuilder) -> Option<Need> {
    let cleanup = &builder.cleanup;
    if !builder.cancellable || cleanup.landings_in_progress > 0 {
        return None;
    }
    if cleanup.bodies_in_progress > 0 {
        return Some(Need::InPlace);
    }
    let pending = cleanup.scopes.iter().any(|scope| !scope.is_empty());
    if pending || !builder.task_scopes.is_empty() {
        Some(Need::Cleanup)
    } else {
        Some(Need::Empty)
    }
}
