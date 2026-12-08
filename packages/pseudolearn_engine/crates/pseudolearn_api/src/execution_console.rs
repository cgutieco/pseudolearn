use super::{ExecutionResource, usage};
use crate::{ApiDiagnostic, ApiError, ConsoleStep, ConsoleTermination};
use pseudolearn_vm::{
    RunExit, machine_error_ranges, machine_event_count, machine_exit_code, machine_output,
    take_machine_events,
};
use serde_json::Value;

impl ExecutionResource {
    pub(crate) fn start_console(request: &crate::ExecuteRequest) -> Result<Self, ApiError> {
        let (program, warnings) = crate::execution_prepare::prepare_program_and_warnings(request)?;
        Self::from_loaded_with_needs(
            request,
            program,
            warnings,
            super::execution_setup::HistoryNeeds::none(),
        )
    }

    pub(crate) fn advance_console(&mut self, maximum: usize) -> Result<(), ApiError> {
        if maximum == 0 {
            return Err(usage("batch size must be positive"));
        }
        self.settle_cancelled_suspension();
        if self.terminal.is_none() {
            let task = self.machine.current_task_id();
            self.activate_ready_host_effect()?;
            self.collect_step_events(task);
            self.drive_batch(maximum)?;
        }
        self.remember_delivered_tape();
        self.delivered = machine_event_count(&self.machine);
        if self.hosts.history_enabled && !self.has_external_effects() {
            self.machine
                .set_effect_checkpoint(pseudolearn_runtime::capture_effect_checkpoint(
                    &self.effects,
                ));
            self.record_checkpoint()?;
        }
        take_machine_events(&mut self.machine);
        if self.hosts.history_enabled {
            self.trim_history()?;
        }
        Ok(())
    }

    pub(crate) fn console_step(&self) -> ConsoleStep<'_> {
        ConsoleStep {
            output: machine_output(&self.machine),
            error_ranges: machine_error_ranges(&self.machine),
            termination: self.console_termination(),
        }
    }

    fn console_termination(&self) -> ConsoleTermination {
        match &self.terminal {
            None | Some(RunExit::Service(_)) => ConsoleTermination::Running,
            Some(RunExit::AwaitingEffect(_)) => {
                let effects = if let Some(Value::Array(list)) = self.concurrent_pending_effects() {
                    list
                } else {
                    self.pending_host_value().into_iter().collect()
                };
                ConsoleTermination::AwaitingEffects(effects)
            }
            Some(RunExit::AwaitingInput) => ConsoleTermination::AwaitingInput,
            Some(other) => ConsoleTermination::Ended {
                completed: matches!(other, RunExit::Completed(_)),
                exit_code: machine_exit_code(&self.machine),
            },
        }
    }

    pub(crate) fn deliver_console_effect(
        &mut self,
        sequence: u64,
        reply: Value,
    ) -> Result<(), ApiError> {
        if !self.execution_mode.allows_external_host() {
            return Err(usage("external effect result rejected in replay mode"));
        }
        let parsed: pseudolearn_runtime::HostReply =
            serde_json::from_value(reply).map_err(|error| usage(&error.to_string()))?;
        self.deliver_parsed_effect_result(sequence, parsed)
    }

    pub(crate) fn supply_console_input(&mut self, text: &str) -> Result<(), ApiError> {
        let pending = self
            .pending_input
            .clone()
            .ok_or_else(|| usage("execution is not awaiting input"))?;
        self.input(pending, text.to_owned())
    }

    pub(crate) fn console_diagnostics(&self) -> Vec<ApiDiagnostic> {
        super::execution_response::collect_diagnostics(
            &self.machine,
            self.terminal.as_ref(),
            &self.warnings,
            (&self.profile, self.source),
        )
    }

    pub(crate) fn console_tape_bytes(&self) -> Result<Vec<u8>, ApiError> {
        serde_json::to_vec(self.effects.tape())
            .map_err(|error| ApiError::InternalFault(error.to_string()))
    }
}
