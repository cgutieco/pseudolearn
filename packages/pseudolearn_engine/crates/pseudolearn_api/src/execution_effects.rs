use super::{ExecutionResource, usage};
use crate::{ApiError, ExecuteRequest};
use pseudolearn_runtime::{EffectSession, ExecutionMode};
use pseudolearn_vm::machine_output;
use pseudolearn_vm::{RunExit, machine_event_count};
use serde_json::Value;

impl ExecutionResource {
    pub(super) fn drive_batch(&mut self, maximum: usize) -> Result<(), ApiError> {
        let initial_count = machine_event_count(&self.machine);
        loop {
            let before = machine_event_count(&self.machine);
            let task = self.machine.current_task_id();
            let exit = self.machine.step_instruction();
            self.capture_step_output()?;
            self.collect_step_events(task);
            let stopped = self.observe_debug_events(before, task);
            if let Some(exit) = exit {
                let again = self.handle_exit(exit)?;
                self.collect_step_events(task);
                if again {
                    continue;
                }
                break;
            }
            if stopped {
                break;
            }
            let emitted = machine_event_count(&self.machine).saturating_sub(initial_count);
            if emitted >= maximum {
                break;
            }
        }
        Ok(())
    }

    fn capture_step_output(&mut self) -> Result<(), ApiError> {
        if !self.hosts.completing_effect {
            return self.capture_console();
        }
        self.output_cursor = machine_output(&self.machine).len();
        self.hosts.completing_effect = false;
        Ok(())
    }

    fn handle_exit(&mut self, exit: RunExit) -> Result<bool, ApiError> {
        if let RunExit::AwaitingEffect(pending) = exit {
            return self.resolve_pending(pending);
        }
        if matches!(exit, RunExit::AwaitingInput) && !self.execution_mode.allows_external_host() {
            return self.replay_input();
        }
        if matches!(exit, RunExit::AwaitingInput) {
            self.issue_input_request()?;
        } else {
            self.pending_input = None;
        }
        self.seal_tape(&exit)?;
        pseudolearn_runtime::HostEffectProvider::close_all(&mut self.host);
        let finished = super::execution_debug::is_final_exit(&exit);
        self.terminal = Some(exit);
        if let (true, Some(debug)) = (finished, self.debug.as_mut()) {
            debug.control_active = false;
        }
        Ok(false)
    }

    fn seal_tape(&mut self, exit: &RunExit) -> Result<(), ApiError> {
        match exit {
            RunExit::Completed(_) | RunExit::Trap(_) => self.seal_abandoned_effects()?,
            RunExit::Cancelled | RunExit::LimitReached { .. } => {
                self.effects.abort();
                return Ok(());
            }
            _ => return Ok(()),
        }
        if exhausts_resources(exit) {
            self.effects.abort();
            return Ok(());
        }
        self.effects
            .finish()
            .map_err(crate::tape_wire::replay_error_to_api)
    }

    fn replay_input(&mut self) -> Result<bool, ApiError> {
        let recorded = self
            .effects
            .resolve(
                pseudolearn_runtime::console_record("read", Vec::new()),
                Vec::new(),
                "committed",
            )
            .map_err(crate::tape_wire::replay_error_to_api)?;
        let text = String::from_utf8(recorded).map_err(|_| usage("replayed input is not text"))?;
        self.options.inputs.push(text.clone());
        self.input_cursor = self.input_cursor.saturating_add(1);
        self.machine.supply_input(text);
        Ok(true)
    }

    pub(super) fn capture_console(&mut self) -> Result<(), ApiError> {
        self.sync_reservations()?;
        self.effects
            .set_current_task(self.machine.current_task_id());
        self.capture_output()?;
        let consumed = self.machine.input_consumed_count();
        while self.input_cursor < consumed {
            let text = self
                .options
                .inputs
                .get(self.input_cursor)
                .ok_or_else(|| usage("missing consumed input"))?;
            self.effects
                .resolve(
                    pseudolearn_runtime::console_record("read", Vec::new()),
                    text.as_bytes().to_vec(),
                    "committed",
                )
                .map_err(crate::tape_wire::replay_error_to_api)?;
            self.input_cursor = self.input_cursor.saturating_add(1);
        }
        Ok(())
    }

    fn capture_output(&mut self) -> Result<(), ApiError> {
        let output = machine_output(&self.machine);
        if let Some(text) = output
            .get(self.output_cursor..)
            .filter(|text| !text.is_empty())
        {
            let bytes = text.as_bytes().to_vec();
            let expected = self
                .effects
                .resolve(
                    pseudolearn_runtime::console_record("write", bytes.clone()),
                    bytes.clone(),
                    "committed",
                )
                .map_err(crate::tape_wire::replay_error_to_api)?;
            if expected != bytes {
                return Err(crate::tape_wire::replay_error_to_api(
                    pseudolearn_runtime::ReplayError::Divergence,
                ));
            }
            self.output_cursor = output.len();
        }
        Ok(())
    }
}

fn exhausts_resources(exit: &RunExit) -> bool {
    let exhausted = pseudolearn_diagnostics::DiagnosticCode::ExecutionResourcesExhausted;
    matches!(exit, RunExit::Trap(trap) if trap.code == exhausted.as_str())
}

pub(super) fn prepare_session(
    request: &ExecuteRequest,
    execution_mode: ExecutionMode,
) -> Result<EffectSession, ApiError> {
    let identity = crate::tape_wire::build_identity(request);
    let maximum = request
        .host
        .as_ref()
        .and_then(|host| host.get("max_tape_bytes"))
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .unwrap_or(pseudolearn_runtime::tape_privacy::DEFAULT_MAX_TAPE_BYTES);
    let effects = if execution_mode.allows_external_host() {
        pseudolearn_runtime::EffectSession::new(identity, maximum)
    } else {
        let tape = request
            .effect_tape
            .as_ref()
            .ok_or_else(|| usage("missing replay tape"))?;
        pseudolearn_runtime::EffectSession::from_tape(
            crate::tape_wire::tape_from_value(tape)?,
            &identity,
        )
        .map_err(crate::tape_wire::replay_error_to_api)?
    };

    Ok(effects)
}

pub(super) fn configure_machine(
    machine: &mut pseudolearn_vm::Machine<'static>,
    request: &ExecuteRequest,
    effects: &EffectSession,
) {
    machine.set_delivery_order(delivery_order(request, effects));
    machine.set_effect_checkpoint(pseudolearn_runtime::capture_effect_checkpoint(effects));
}

fn delivery_order(request: &ExecuteRequest, effects: &EffectSession) -> Vec<u64> {
    if effects.is_replaying() {
        return pseudolearn_runtime::delivery_order(effects.tape());
    }
    request
        .host
        .as_ref()
        .and_then(|host| host.get("orden_entrega"))
        .and_then(Value::as_array)
        .map(|order| order.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default()
}

pub(super) fn prepare_host(
    request: &ExecuteRequest,
    mode: ExecutionMode,
) -> Result<pseudolearn_runtime::ExecutionHostProvider, ApiError> {
    if !mode.allows_external_host() {
        return Ok(pseudolearn_runtime::ExecutionHostProvider::default());
    }
    request
        .host
        .as_ref()
        .map(pseudolearn_runtime::ExecutionHostProvider::from_value)
        .transpose()
        .map(|host| host.unwrap_or_default())
        .map_err(|error| usage(error.code()))
}
