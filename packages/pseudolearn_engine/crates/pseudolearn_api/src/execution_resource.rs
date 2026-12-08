pub(crate) use crate::execution_prepare::{checkpoint_store, prepare_program_and_warnings, usage};
use crate::{ApiDiagnostic, ApiError, ExecuteRequest};
use pseudolearn_timeline::CheckpointStore;
use pseudolearn_vm::{
    LoadedProgram, Machine, RunExit, RunOptions, machine_event_count, take_machine_events,
};
use serde_json::Value;
use std::sync::{Arc, atomic::AtomicBool};

pub(crate) use execution_queries::reject_task_alias;

#[cfg(test)]
#[path = "execution_resource_tests.rs"]
mod execution_resource_tests;

#[path = "execution_bulk.rs"]
mod execution_bulk;
#[path = "execution_console.rs"]
mod execution_console;
#[path = "execution_debug.rs"]
mod execution_debug;
#[path = "execution_effects.rs"]
mod execution_effects;
#[path = "execution_history.rs"]
mod execution_history;
#[path = "execution_host.rs"]
mod execution_host;
#[path = "execution_host_batch.rs"]
mod execution_host_batch;
#[path = "execution_host_delivery.rs"]
mod execution_host_delivery;
#[path = "execution_host_preflight.rs"]
mod execution_host_preflight;
#[path = "execution_input.rs"]
mod execution_input;
#[path = "execution_queries.rs"]
mod execution_queries;
#[path = "execution_response.rs"]
mod execution_response;
#[path = "execution_setup.rs"]
mod execution_setup;
#[path = "execution_shadow.rs"]
mod execution_shadow;
#[path = "execution_tape_window.rs"]
mod execution_tape_window;
#[path = "history_operations.rs"]
mod history_operations;
#[path = "inspection_operations.rs"]
mod inspection_operations;

const CHECKPOINT_STRIDE: usize = 256;

use execution_host_batch::HostBookkeeping;
pub(crate) use execution_input::{InputRequest, parse_input};
pub(crate) use execution_setup::HistoryNeeds;

pub(crate) struct ExecutionResource {
    resource_id: u64,
    program: LoadedProgram,
    machine: Machine<'static>,
    initial_state: Value,
    store: CheckpointStore,
    checkpoint_stride: usize,
    last_checkpoint_count: usize,
    retained_start: usize,
    options: RunOptions,
    network_limits: pseudolearn_runtime::NetworkLimits,
    terminal: Option<RunExit>,
    delivered: usize,
    retained_events: usize,
    cancelled: Arc<AtomicBool>,
    profile: String,
    warnings: Vec<ApiDiagnostic>,
    sources: crate::execution_sources::ExecutionSources,
    debug: Option<crate::debug_model::DebugSession>,
    syntax_profile: String,
    source: Option<crate::ApiSourceIdentity>,
    execution_mode: pseudolearn_timeline::ExecutionMode,
    effects: pseudolearn_runtime::EffectSession,
    output_cursor: usize,
    input_cursor: usize,
    host: pseudolearn_runtime::ExecutionHostProvider,
    detached_effects: bool,
    cancel_on_effect: Option<u64>,
    pending_host: Option<pseudolearn_runtime::HostEffectRequest>,
    pending_input: Option<InputRequest>,
    next_input_request_id: u64,
    hosts: HostBookkeeping,
}

impl ExecutionResource {
    pub(crate) fn start(request: &ExecuteRequest) -> Result<Self, ApiError> {
        let (program, warnings) = prepare_program_and_warnings(request)?;
        Self::from_loaded(request, program, warnings)
    }

    pub(crate) fn from_loaded(
        request: &ExecuteRequest,
        program: LoadedProgram,
        warnings: Vec<ApiDiagnostic>,
    ) -> Result<Self, ApiError> {
        Self::from_loaded_with_needs(
            request,
            program,
            warnings,
            execution_setup::HistoryNeeds::required(),
        )
    }

    pub(crate) fn from_loaded_with_needs(
        request: &ExecuteRequest,
        program: LoadedProgram,
        warnings: Vec<ApiDiagnostic>,
        needs: execution_setup::HistoryNeeds,
    ) -> Result<Self, ApiError> {
        let (prepared, initialized) = execution_setup::prepare(request, program, needs)?;
        Ok(Self::from_prepared(
            request,
            warnings,
            (prepared, needs.history),
            initialized,
        ))
    }

    fn from_prepared(
        request: &ExecuteRequest,
        warnings: Vec<ApiDiagnostic>,
        (prepared, history_enabled): (execution_setup::PreparedExecution, bool),
        initialized: execution_setup::InitializedMachine,
    ) -> Self {
        Self {
            hosts: HostBookkeeping::new(request, &prepared, history_enabled),
            resource_id: 0,
            program: initialized.program,
            machine: initialized.machine,
            initial_state: initialized.initial_state,
            store: initialized.store,
            checkpoint_stride: CHECKPOINT_STRIDE,
            last_checkpoint_count: 0,
            retained_start: 0,
            options: initialized.options,
            network_limits: prepared.network_limits,
            terminal: None,
            delivered: 0,
            retained_events: usize::MAX,
            cancelled: prepared.cancelled,
            profile: request.profile.clone(),
            warnings,
            sources: crate::execution_sources::ExecutionSources::single(request),
            debug: None,
            syntax_profile: request.profile.clone(),
            source: request.source,
            execution_mode: prepared.execution_mode,
            effects: prepared.effects,
            output_cursor: 0,
            input_cursor: 0,
            host: prepared.host,
            detached_effects: prepared.detached_effects,
            cancel_on_effect: prepared.cancel_on_effect,
            pending_host: None,
            pending_input: None,
            next_input_request_id: 1,
        }
    }

    pub(crate) fn set_resource_id(&mut self, resource_id: u64) {
        self.resource_id = resource_id;
    }

    pub(crate) fn use_locale(&mut self, locale: String) {
        self.profile = locale;
    }

    pub(crate) fn attach_view(&mut self, view: crate::program_view::ProgramView) {
        self.sources.views.insert(view.source_id().value(), view);
    }

    pub(crate) fn attach_sources(&mut self, sources: crate::execution_sources::ExecutionSources) {
        self.sources = sources;
    }

    fn advance_batch(
        &mut self,
        maximum: usize,
        tape_start: Option<usize>,
    ) -> Result<Value, ApiError> {
        if maximum == 0 {
            return Err(usage("batch size must be positive"));
        }
        if self.debug.is_some() && maximum > 4096 {
            return Err(usage("debug batch exceeds limit"));
        }
        if self
            .debug
            .as_ref()
            .is_some_and(|debug| debug.history_direction.is_some())
        {
            return self.advance_history(maximum);
        }
        self.hosts.shadow.log_advance(maximum);
        self.settle_cancelled_suspension();
        if self.terminal.is_none() && !self.debug.as_ref().is_some_and(|debug| debug.stopped) {
            let task = self.machine.current_task_id();
            self.activate_ready_host_effect()?;
            self.collect_step_events(task);
            self.drive_batch(maximum)?;
        }

        let mut response = self.tip_response();
        self.add_effect_observation(&mut response, tape_start);
        self.settle_delivery(&mut response)?;
        Ok(response)
    }

    fn settle_delivery(&mut self, response: &mut Value) -> Result<(), ApiError> {
        self.delivered = machine_event_count(&self.machine);
        if self.hosts.history_enabled && !self.has_external_effects() {
            self.machine
                .set_effect_checkpoint(pseudolearn_runtime::capture_effect_checkpoint(
                    &self.effects,
                ));
            self.record_checkpoint()?;
        }
        self.capture_debug_response(response)?;
        take_machine_events(&mut self.machine);
        if self.hosts.history_enabled {
            self.trim_history()?;
        }
        Ok(())
    }

    pub(crate) fn initial_state(&self) -> Result<Value, ApiError> {
        Ok(self.initial_state.clone())
    }
}
