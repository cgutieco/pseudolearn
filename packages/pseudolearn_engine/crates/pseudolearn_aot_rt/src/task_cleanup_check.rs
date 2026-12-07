use crate::context::AotRuntimeContext;
use crate::guard::run_entry;
use crate::task_state::Landing;
use pseudolearn_runtime::{TaskId, TaskState};
use std::collections::BTreeMap;

pub(crate) type CancelPoints = BTreeMap<TaskId, BTreeMap<u32, Landing>>;

pub(crate) fn cancellation_deferred_here(
    state: Option<TaskState>,
    cleanup_depth: Option<u32>,
    depth: u32,
) -> bool {
    state == Some(TaskState::Cleaning) && cleanup_depth == Some(depth)
}

pub(crate) fn retire_point(points: &mut CancelPoints, task: TaskId, depth: u32) {
    if let Some(frames) = points.get_mut(&task) {
        frames.remove(&depth);
    }
}

pub(crate) fn next_point(points: &mut CancelPoints, task: TaskId, depth: u32) -> Option<Landing> {
    retire_point(points, task, depth);
    points
        .get_mut(&task)
        .and_then(|frames| frames.pop_last())
        .map(|(_, point)| point)
}

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_task_cleanup_check(context: *mut AotRuntimeContext, site: u32) -> u32 {
    run_entry(context, site, |entry| {
        let depth = entry.context.frame_depth;
        let tasks = entry.engine.tasks_mut()?;
        let current = tasks.current;
        let deferred = cancellation_deferred_here(
            tasks.agenda.state(current),
            tasks.cleanup_depths.get(&current).copied(),
            depth,
        );
        if deferred {
            retire_point(&mut tasks.cancel_points, current, depth);
        }
        Ok(u64::from(deferred))
    })
}
