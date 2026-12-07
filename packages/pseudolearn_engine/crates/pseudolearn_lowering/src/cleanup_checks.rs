use crate::builder::FunctionBuilder;
use crate::environment::VariableEnvironment;
use crate::expressions::ExpressionContext;
use pseudolearn_ir::Operation;

pub(crate) fn emit_after(
    context: &ExpressionContext<'_>,
    environment: &VariableEnvironment,
    builder: &mut FunctionBuilder,
    depth: usize,
) {
    let Some(source) = builder.current_block else {
        return;
    };
    let landing = builder.create_block();
    builder.emit_void(
        Operation::TaskCleanupCheck,
        vec![crate::suspension_points::target(landing)],
        None,
    );
    let closed = builder.cleanup.scopes.split_off(depth);
    crate::suspension_points::emit_cleanup_landing(context, environment, builder, (landing, None));
    builder.cleanup.scopes.extend(closed);
    builder.current_block = Some(source);
}
