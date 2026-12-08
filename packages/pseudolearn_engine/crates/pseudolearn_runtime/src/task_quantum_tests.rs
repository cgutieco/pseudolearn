use crate::{TaskId, TaskQuantum};

#[test]
fn accumulates_small_blocks_until_the_exact_quantum() {
    let mut quantum = TaskQuantum::default();
    for _ in 0..1023 {
        quantum.charge(TaskId(0), 1);
        assert!(!quantum.at_backedge(TaskId(0), true));
    }
    quantum.charge(TaskId(0), 1);
    assert!(quantum.at_backedge(TaskId(0), true));
    assert!(!quantum.at_backedge(TaskId(0), true));
}

#[test]
fn empty_queue_resets_a_consumed_quantum_without_suspending() {
    let mut quantum = TaskQuantum::default();
    quantum.charge(TaskId(0), 1024);
    assert!(!quantum.at_backedge(TaskId(0), false));
    assert!(!quantum.at_backedge(TaskId(0), true));
}

#[test]
fn separates_tasks_resets_on_resume_and_handles_overflow() {
    let mut quantum = TaskQuantum::default();
    quantum.charge(TaskId(1), u64::MAX);
    quantum.charge(TaskId(1), 1);
    assert!(!quantum.at_backedge(TaskId(0), true));
    assert!(quantum.at_backedge(TaskId(1), true));
    quantum.charge(TaskId(1), 1024);
    quantum.resumed(TaskId(1));
    assert!(!quantum.at_backedge(TaskId(1), true));
}

#[test]
fn would_yield_predicts_the_backedge_decision_without_consuming_mass() {
    let cases = [
        (1023, TaskId(0), true),
        (1024, TaskId(0), false),
        (1024, TaskId(1), true),
        (1024, TaskId(0), true),
    ];
    for (mass, task, ready) in cases {
        let mut quantum = TaskQuantum::default();
        quantum.charge(TaskId(0), mass);
        let predicted = quantum.would_yield(task, ready);
        assert_eq!(quantum.would_yield(task, ready), predicted);
        assert_eq!(quantum.at_backedge(task, ready), predicted);
    }
}

#[test]
fn would_yield_is_false_before_any_task_runs() {
    let quantum = TaskQuantum::default();
    assert!(!quantum.would_yield(TaskId(0), true));
}

#[test]
fn expired_resets_mass_only_when_current_task_reaches_quantum() {
    let mut quantum = TaskQuantum::default();
    assert!(!quantum.expired(TaskId(0)));
    quantum.charge(TaskId(0), 1023);
    assert!(!quantum.expired(TaskId(0)));
    quantum.charge(TaskId(0), 1);
    assert!(!quantum.expired(TaskId(1)));
    assert!(quantum.expired(TaskId(0)));
    assert!(!quantum.expired(TaskId(0)));
}
