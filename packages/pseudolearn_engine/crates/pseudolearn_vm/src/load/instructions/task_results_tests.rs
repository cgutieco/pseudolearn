use crate::dispatch::TaskOp;
use crate::load::load;
use pseudolearn_bytecode::compile_text;

fn task_operations(body: &str) -> Result<Vec<TaskOp>, String> {
    let source = format!(
        "module P es\nfunc suspendible @main() -> unit {{\nb0() mass 0:\n  return\n}}\nfunc suspendible @worker() -> unit {{\n{body}}}\n"
    );
    let compiled = compile_text(&source).map_err(|error| format!("{error:?}"))?;
    let loaded = load(&compiled).map_err(|error| format!("{error:?}"))?;
    let worker = loaded
        .inner
        .functions
        .get(1)
        .ok_or_else(|| "missing worker".to_owned())?;
    let fast = worker.task_operations.len() / 2;
    Ok(worker.task_operations.iter().take(fast).copied().collect())
}

const BRIDGED: &str = "b0() mass 0:\n  jump b1()\nb1() mass 0:\n  task.cancel_point b2()\n  task.yield_check @1:1-1:2\n  jump b1()\nb2() mass 0:\n  return\n";

const UNGUARDED: &str = "b0() mass 0:\n  task.cancel_point b1()\n  task.cleanup_check b1()\n  jump b2()\nb1() mass 0:\n  jump b2()\nb2() mass 0:\n  return\n";

#[test]
fn a_cancel_point_before_a_yield_check_is_decoded_as_guarded() {
    let operations = task_operations(BRIDGED);
    assert!(
        operations.as_ref().is_ok_and(|operations| operations
            .iter()
            .any(|operation| matches!(operation, TaskOp::GuardedCancelPoint { .. }))),
        "{operations:?}"
    );
    assert!(operations.is_ok_and(|operations| {
        !operations
            .iter()
            .any(|operation| matches!(operation, TaskOp::CancelPoint { .. }))
    }));
}

#[test]
fn a_cancel_point_elsewhere_stays_unguarded_and_the_cleanup_check_is_decoded() {
    let operations = task_operations(UNGUARDED);
    assert!(
        operations.as_ref().is_ok_and(|operations| matches!(
            operations.as_slice(),
            [TaskOp::CancelPoint { .. }, TaskOp::CleanupCheck { .. }]
        )),
        "{operations:?}"
    );
}

#[test]
fn a_cleanup_check_with_a_missing_landing_is_rejected() {
    let operations = task_operations("b0() mass 0:\n  task.cleanup_check b7()\n  return\n");
    assert!(operations.is_err());
}
