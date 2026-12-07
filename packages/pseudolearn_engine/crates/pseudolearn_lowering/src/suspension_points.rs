use crate::builder::FunctionBuilder;
use crate::environment::VariableEnvironment;
use crate::expressions::{ExpressionContext, ExpressionState};
use pseudolearn_ir::{BlockId, IrSpan, Operand, Operation};

pub(crate) fn prepare(state: &mut ExpressionState<'_, '_>, span: Option<IrSpan>) {
    let original = state.builder.current_block;
    let cancelled = state.builder.create_block();
    state
        .builder
        .emit_void(Operation::TaskCancelPoint, vec![target(cancelled)], None);
    let landing = (cancelled, span);
    emit_cleanup_landing(state.context, state.environment, state.builder, landing);
    state.builder.current_block = original;
    for (scope, exit, depth) in state.builder.scope_exits.clone() {
        let aborted = state.builder.create_block();
        state.builder.emit_void(
            Operation::TaskScopeBoundary,
            vec![Operand::Value(scope), target(aborted)],
            None,
        );
        state.builder.set_current_block(aborted);
        let mut environment = state.environment.clone();
        let scope_depth = state
            .builder
            .task_scopes
            .iter()
            .position(|active| *active == scope)
            .unwrap_or(0);
        crate::task_scopes::emit_active_scope_joins(scope_depth, span, state.builder);
        crate::cleanup_edges::emit(state.context, &mut environment, state.builder, depth);
        state
            .builder
            .emit_void(Operation::Jump, vec![target(exit)], None);
        state.builder.current_block = original;
    }
}

pub(crate) fn target(block: BlockId) -> Operand {
    Operand::BlockTarget {
        target_block: block,
        arguments: Vec::new(),
    }
}

pub(crate) fn emit_cleanup_landing(
    context: &ExpressionContext<'_>,
    environment: &VariableEnvironment,
    builder: &mut FunctionBuilder,
    (landing, span): (BlockId, Option<IrSpan>),
) {
    builder.set_current_block(landing);
    let mut environment = environment.clone();
    builder.cleanup.landings_in_progress = builder.cleanup.landings_in_progress.saturating_add(1);
    crate::task_scopes::emit_active_scope_joins(0, span, builder);
    crate::cleanup_edges::emit(context, &mut environment, builder, 0);
    builder.emit_void(Operation::Return, Vec::new(), span);
    builder.cleanup.landings_in_progress = builder.cleanup.landings_in_progress.saturating_sub(1);
}
