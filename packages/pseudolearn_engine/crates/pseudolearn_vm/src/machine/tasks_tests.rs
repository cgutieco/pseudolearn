use pseudolearn_bytecode::compile_text;
use pseudolearn_runtime::{TaskId, TaskState};

use super::super::{Fuel, RunExit, RunOptions, create_owned_machine, load};
use super::tasks::VmTasks;

#[test]
fn task_free_state_has_no_root_agenda_entry() {
    let tasks = VmTasks::with_task_limit(10, false);

    assert!(!tasks.enabled);
    assert!(!tasks.current_is_running());
    assert_eq!(tasks.agenda.state(TaskId(0)), None);
}

#[test]
fn task_runtime_starts_with_a_running_root() {
    let tasks = VmTasks::with_task_limit(10, true);

    assert!(tasks.enabled);
    assert!(tasks.current_is_running());
    assert_eq!(tasks.agenda.state(TaskId(0)), Some(TaskState::Running));
}

#[test]
fn current_is_running_tracks_agenda_across_task_transitions() -> Result<(), String> {
    let source = "\
module P es
func suspendible @worker() -> i64 {
b0() mass 0:
  %0 = const.i64 0
  %1 = const.i64 1500
  %2 = const.i64 1
  jump b1(%0)
b1(%3: i64) mass 1:
  stmt.enter @1:1-1:5
  stmt.exit @1:1-1:5
  %4 = int.cmp lt, %3, %1
  branch %4, b2(), b3()
b2() mass 0:
  %5 = int.add %3, %2 @2:1-2:5
  task.yield_check @3:1-3:5
  jump b1(%5)
b3() mass 0:
  return %3
}
func suspendible @main() -> unit {
b0() mass 0:
  %0 = task.scope_open @4:1-4:5
  %1 = task.spawn %0, @worker() @5:1-5:5
  %2 = task.spawn %0, @worker() @6:1-6:5
  %3 = task.await %1, i64 @7:1-7:5
  %4 = task.await %2, i64 @8:1-8:5
  task.scope_join %0 @9:1-9:5
  out.write %3, newline @10:1-10:5
  return
}
";
    let bytecode = compile_text(source).map_err(|error| format!("{error:?}"))?;
    let loaded = load(&bytecode).map_err(|error| format!("{error:?}"))?;
    let mut machine = create_owned_machine(loaded, Fuel::unlimited(), RunOptions::default())
        .map_err(|error| format!("{error:?}"))?;

    loop {
        let expected = machine
            .tasks
            .agenda
            .state(machine.tasks.current)
            .is_some_and(|state| matches!(state, TaskState::Running | TaskState::Cleaning));
        assert_eq!(machine.tasks.current_is_running(), expected);
        let next = machine.events.len().saturating_add(1);
        if let Some(exit) = machine.run_to_boundary(next) {
            assert!(matches!(exit, RunExit::Completed(_)));
            assert_eq!(machine.output, "1500\n");
            break;
        }
    }
    Ok(())
}
