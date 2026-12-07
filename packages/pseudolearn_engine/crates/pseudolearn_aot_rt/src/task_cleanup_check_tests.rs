use crate::task_cleanup_check::{
    CancelPoints, cancellation_deferred_here, next_point, retire_point,
};
use crate::task_state::Landing;
use pseudolearn_runtime::{TaskId, TaskState};
use std::collections::BTreeMap;

fn landing(depth: u32, index: u32) -> Landing {
    Landing {
        depth,
        index,
        ..Landing::default()
    }
}

fn points(task: TaskId, depths: &[u32]) -> CancelPoints {
    let frames = depths
        .iter()
        .map(|depth| (*depth, landing(*depth, depth.saturating_mul(10))))
        .collect();
    BTreeMap::from([(task, frames)])
}

#[test]
fn cancellation_is_deferred_only_while_cleaning_at_the_same_depth() {
    assert!(cancellation_deferred_here(
        Some(TaskState::Cleaning),
        Some(2),
        2
    ));
    assert!(!cancellation_deferred_here(
        Some(TaskState::Cleaning),
        Some(1),
        2
    ));
    assert!(!cancellation_deferred_here(
        Some(TaskState::Ready),
        Some(2),
        2
    ));
    assert!(!cancellation_deferred_here(
        Some(TaskState::Cleaning),
        None,
        0
    ));
    assert!(!cancellation_deferred_here(None, Some(0), 0));
}

#[test]
fn returning_from_a_cleanup_never_chains_to_the_point_of_its_own_frame() {
    let task = TaskId(1);
    let mut registered = points(task, &[1, 3]);
    assert_eq!(next_point(&mut registered, task, 3), Some(landing(1, 10)));
    assert_eq!(registered.get(&task).map(BTreeMap::len), Some(0));
}

#[test]
fn returning_without_caller_points_ends_the_chain() {
    let task = TaskId(0);
    let mut registered = points(task, &[0]);
    assert_eq!(next_point(&mut registered, task, 0), None);
    assert_eq!(next_point(&mut CancelPoints::new(), task, 0), None);
}

#[test]
fn retiring_a_point_leaves_other_frames_and_tasks_untouched() {
    let mut registered = points(TaskId(0), &[0, 1]);
    registered.extend(points(TaskId(4), &[1]));
    retire_point(&mut registered, TaskId(0), 1);
    retire_point(&mut registered, TaskId(9), 1);
    assert_eq!(
        registered
            .get(&TaskId(0))
            .map(|frames| frames.keys().copied().collect::<Vec<_>>()),
        Some(vec![0])
    );
    assert_eq!(registered.get(&TaskId(4)).map(BTreeMap::len), Some(1));
}
