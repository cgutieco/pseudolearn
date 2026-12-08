use pseudolearn_bytecode::compile_text;

use super::load;
use crate::{Fuel, RunExit, RuntimeValue, run_loaded};

#[test]
fn task_free_bytecode_does_not_enable_task_runtime() {
    let source =
        "module P es\nfunc @main() -> i64 {\nb0() mass 0:\n  %0 = const.i64 42\n  return %0\n}\n";
    let compiled = compile_text(source);
    assert!(compiled.is_ok());
    let Some(bytecode) = compiled.ok() else {
        return;
    };
    let loaded = load(&bytecode);
    assert!(loaded.is_ok());
    let Some(loaded) = loaded.ok() else {
        return;
    };
    assert!(!loaded.uses_task_runtime());
    assert_eq!(loaded.inner.functions.len(), 1);
    let Some(function) = loaded.inner.functions.first() else {
        return;
    };
    assert!(function.task_operations.is_empty());
    assert!(function.task_operation_indices.is_empty());
    assert!(function.probed_task_operation_indices.is_empty());
}

#[test]
fn yield_check_alone_elides_task_runtime_and_runs_over_quantum() -> Result<(), String> {
    let source = "\
module P es
func @main() -> i64 {
b0() mass 0:
  %0 = const.i64 0
  %1 = const.i64 2500
  %2 = const.i64 1
  jump b1(%0)
b1(%3: i64) mass 1:
  stmt.enter @1:1-1:5
  stmt.exit @1:1-1:5
  %4 = int.cmp lt, %3, %1
  branch %4, b2(), b3()
b2() mass 0:
  %5 = int.add %3, %2 @2:1-2:5
  task.yield_check @1:1-1:5
  jump b1(%5)
b3() mass 0:
  return %3
}
";
    let bytecode = compile_text(source).map_err(|error| format!("{error:?}"))?;
    let loaded = load(&bytecode).map_err(|error| format!("{error:?}"))?;
    assert!(!loaded.uses_task_runtime());
    let function = loaded.inner.functions.first().ok_or("missing main")?;
    assert!(function.task_operations.is_empty());
    assert!(
        function
            .code
            .contains(&crate::dispatch::CompactOp::ElidedYield)
    );
    let outcome = run_loaded(&loaded, Fuel::unlimited());
    assert_eq!(
        outcome.exit,
        RunExit::Completed(Some(RuntimeValue::Scalar(2500)))
    );
    Ok(())
}

#[test]
fn task_bytecode_and_suspendible_forms_enable_task_runtime() {
    let sources = [
        "module P es\nfunc suspendible @main() -> unit {\nb0() mass 0:\n %0 = const.str \"kept\" @1:1-1:5\n %1 = task.scope_open @1:1-1:5\n %2 = task.spawn %1, @worker() @2:1-2:5\n %3 = task.await %2, i64 @3:1-3:5\n task.scope_join %1 @4:1-4:5\n out.write %0, newline @5:1-5:5\n out.write %3, newline @6:1-6:5\n return\n}\nfunc suspendible @worker() -> i64 {\nb0() mass 0:\n %0 = const.i64 42\n return %0\n}\n",
        "module P es\nfunc @main() -> i64 {\nb0() mass 0:\n %0 = const.i64 1\n return %0\n}\nfunc suspendible @uncalled() -> unit {\nb0() mass 0:\n %0 = task.scope_open @1:1-1:5\n %1 = task.spawn %0, @worker() @2:1-2:5\n %2 = task.await %1, i64 @3:1-3:5\n task.scope_join %0 @4:1-4:5\n return\n}\nfunc suspendible @worker() -> i64 {\nb0() mass 0:\n %0 = const.i64 7\n return %0\n}\n",
        "module P es\nfunc suspendible @main() -> i64 {\nb0() mass 0:\n %0 = call.suspendible @helper() @1:1-1:5\n return %0\n}\nfunc suspendible @helper() -> i64 {\nb0() mass 0:\n %0 = const.i64 9\n return %0\n}\n",
    ];
    for source in sources {
        let compiled = compile_text(source);
        assert!(compiled.is_ok());
        let Some(bytecode) = compiled.ok() else {
            return;
        };
        let loaded = load(&bytecode);
        assert!(loaded.is_ok());
        let Some(loaded) = loaded.ok() else {
            return;
        };
        assert!(loaded.uses_task_runtime());
    }
}
