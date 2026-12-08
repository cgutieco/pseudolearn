use super::{ExecutionResource, checkpoint_store, usage};
use crate::ApiError;
use pseudolearn_vm::{Machine, machine_event_count};
use serde_json::{Value, json};

impl ExecutionResource {
    pub(crate) fn horizon(&self) -> Value {
        let first = self.retained_start.max(self.store.stats().horizon);
        json!({"first":first,"last":self.delivered.saturating_sub(1)})
    }

    pub(crate) fn configure_retention(&mut self, events: usize) -> Result<(), ApiError> {
        if events == 0 {
            return Err(usage("retention must be positive"));
        }
        self.retained_events = events;
        self.trim_history()
    }

    pub(super) fn record_checkpoint(&mut self) -> Result<(), ApiError> {
        let event_count = machine_event_count(&self.machine);
        if event_count
            < self
                .last_checkpoint_count
                .saturating_add(self.checkpoint_stride)
        {
            return Ok(());
        }
        self.store
            .record(&self.machine, event_count.saturating_sub(1))
            .map_err(|error| ApiError::InternalFault(format!("{error:?}")))?;
        self.last_checkpoint_count = event_count;
        self.retained_start = self.retained_start.max(self.store.stats().horizon);
        Ok(())
    }

    pub(super) fn machine_at(&self, event: usize) -> Result<Machine<'_>, ApiError> {
        if !self.hosts.history_enabled
            || event >= self.delivered
            || event < self.retained_start.max(self.store.stats().horizon)
        {
            return Err(usage("event outside retained horizon"));
        }
        if self.shadow_active() {
            return self.shadow_machine(event);
        }
        let (image, _) = self
            .store
            .image_at(event)
            .map_err(|_| usage("event outside retained horizon"))?;
        let mut options = self.options.clone();
        options.cancelled = None;
        let machine = pseudolearn_timeline::replay_machine_with_effects(
            &self.program,
            image,
            event,
            (&options, self.effects.tape()),
        )
        .map_err(|_| usage("unreachable event"))?;
        Ok(machine)
    }

    pub(super) fn trim_history(&mut self) -> Result<(), ApiError> {
        let first = self.delivered.saturating_sub(self.retained_events);
        if first > self.retained_start {
            let base = self.machine_at(first)?;
            let mut store = checkpoint_store(&self.options);
            store
                .record(&base, first)
                .map_err(|error| ApiError::InternalFault(format!("{error:?}")))?;
            let latest = self.delivered.saturating_sub(1);
            if latest > first {
                store
                    .record(&self.machine, latest)
                    .map_err(|error| ApiError::InternalFault(format!("{error:?}")))?;
            }
            self.store = store;
            self.retained_start = first;
            self.last_checkpoint_count = self.delivered;
        }
        Ok(())
    }
}
