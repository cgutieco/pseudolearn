use pseudolearn_runtime::{EffectSession, ReplayError};
use pseudolearn_vm::{Machine, PendingEffectRequest};

#[cfg(test)]
#[path = "effect_reservations_tests.rs"]
mod effect_reservations_tests;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ReservationSync {
    last_generation: Option<u64>,
}

impl ReservationSync {
    pub fn sync(
        &mut self,
        session: &mut EffectSession,
        machine: &Machine<'_>,
    ) -> Result<(), ReplayError> {
        let generation = machine.effect_set_generation();
        if self.last_generation == Some(generation) {
            return Ok(());
        }
        sync_effect_reservations(session, machine)?;
        self.last_generation = Some(generation);
        Ok(())
    }

    pub fn invalidate(&mut self) {
        self.last_generation = None;
    }
}

pub fn sync_effect_reservations(
    session: &mut EffectSession,
    machine: &Machine<'_>,
) -> Result<(), ReplayError> {
    let mut sequences: Vec<u64> = machine
        .pending_effect_requests()
        .iter()
        .chain(machine.abandoned_effect_requests().iter())
        .map(|request| request.effect_seq)
        .collect();
    sequences.sort_unstable();
    session.reserve(&sequences)
}

pub fn prepare_effect_delivery(
    session: &mut EffectSession,
    machine: &Machine<'_>,
    pending: &PendingEffectRequest,
) -> Result<(), ReplayError> {
    sync_effect_reservations(session, machine)?;
    session.use_reservation(pending.effect_seq);
    session.set_current_task(pending.task_id);
    Ok(())
}
