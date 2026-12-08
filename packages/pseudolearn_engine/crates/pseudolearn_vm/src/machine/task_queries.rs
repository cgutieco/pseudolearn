use super::Machine;

#[cfg(test)]
#[path = "task_queries_tests.rs"]
mod task_queries_tests;

impl Machine<'_> {
    pub fn set_delivery_order(&mut self, order: Vec<u64>) {
        self.tasks.delivery_order = order;
    }

    pub fn task_summaries(&self) -> Vec<pseudolearn_runtime::TaskSummary> {
        self.tasks.agenda.summaries()
    }

    pub fn channel_snapshot(&self, identity: u64) -> Option<pseudolearn_runtime::ChannelSnapshot> {
        self.tasks
            .channels
            .snapshot(pseudolearn_runtime::TaskChannelId(identity))
    }

    pub fn current_task_id(&self) -> u64 {
        self.tasks.current.0
    }

    pub fn pending_effect_requests(&self) -> Vec<crate::PendingEffectRequest> {
        let mut requests: Vec<_> = self.tasks.pending_effects.values().cloned().collect();
        requests.sort_by_key(|request| request.effect_seq);
        requests
    }

    pub fn abandoned_effect_requests(&self) -> Vec<crate::PendingEffectRequest> {
        self.tasks.abandoned_requests.clone()
    }

    pub fn effect_set_generation(&self) -> u64 {
        self.tasks.effect_set_generation
    }
}
