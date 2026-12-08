use super::Machine;
use crate::events::TraceEvent;
use crate::{RunExit, evaluate::INVALID_BYTECODE};

#[cfg(test)]
#[path = "boundary_tests.rs"]
mod boundary_tests;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BoundaryState {
    pub(crate) hit: bool,
    pub(crate) event_target: usize,
}

impl Default for BoundaryState {
    fn default() -> Self {
        Self {
            hit: false,
            event_target: usize::MAX,
        }
    }
}

impl Machine<'_> {
    pub(crate) fn push_event(&mut self, event: TraceEvent) {
        self.events.push(event);
        if self.events_dropped.saturating_add(self.events.len()) >= self.boundary.event_target {
            self.boundary.hit = true;
        }
    }

    pub(super) fn abandon_pending_effect(&mut self, task: pseudolearn_runtime::TaskId) {
        if self.tasks.abandon_pending_effect(task) {
            self.boundary.hit = true;
        }
    }

    pub fn run_to_boundary(&mut self, event_target: usize) -> Option<RunExit> {
        self.boundary.hit = false;
        self.boundary.event_target = event_target;
        if self.tasks.enabled {
            self.execute_until_boundary::<true>()
        } else {
            self.execute_until_boundary::<false>()
        }
    }

    fn execute_until_boundary<const TASK_RUNTIME: bool>(&mut self) -> Option<RunExit> {
        let mut observer = super::profile::NoOpcodeObserver;
        loop {
            if TASK_RUNTIME && let Some(request) = self.tasks.pending_delivery.take() {
                return Some(RunExit::AwaitingEffect(request));
            }
            if TASK_RUNTIME && !self.tasks.current_is_running() {
                return Some(RunExit::Trap(crate::VmTrap::new(INVALID_BYTECODE, None)));
            }
            if let Some(exit) = self.execute_instruction::<TASK_RUNTIME, _>(&mut observer) {
                return Some(exit);
            }
            if self.boundary.hit {
                return None;
            }
        }
    }
}
