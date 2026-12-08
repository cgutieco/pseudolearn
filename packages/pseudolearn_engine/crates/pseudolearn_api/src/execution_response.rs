use super::ExecutionResource;
use pseudolearn_vm::{
    Machine, RunExit, machine_error_ranges, machine_events, machine_exit_code, machine_output,
};
use serde_json::{Value, json};

pub(super) struct AdvanceResponseInput<'borrow, 'program> {
    pub machine: &'borrow Machine<'program>,
    pub start: usize,
    pub terminal: Option<&'borrow RunExit>,
    pub profile: &'borrow str,
    pub warnings: &'borrow [crate::ApiDiagnostic],
    pub sources: &'borrow crate::execution_sources::ExecutionSources,
    pub source: Option<crate::ApiSourceIdentity>,
}

pub(super) fn collect_diagnostics(
    machine: &Machine<'_>,
    terminal: Option<&RunExit>,
    warnings: &[crate::ApiDiagnostic],
    (profile, source): (&str, Option<crate::ApiSourceIdentity>),
) -> Vec<crate::ApiDiagnostic> {
    let mut diagnostics = warnings.to_vec();
    diagnostics.extend(
        machine
            .execution_diagnostics()
            .iter()
            .map(|trap| crate::execution_wire::diagnostic(trap, profile, source)),
    );
    if let Some(RunExit::Trap(trap)) = terminal {
        diagnostics.push(crate::execution_wire::diagnostic(trap, profile, source));
    }
    diagnostics
}

pub(super) fn advance_response(input: AdvanceResponseInput<'_, '_>) -> Value {
    let events = machine_events(input.machine)
        .get(input.start..)
        .unwrap_or_default()
        .iter()
        .map(|event| input.sources.event(event))
        .collect::<Vec<_>>();
    let termination = input
        .terminal
        .map(crate::execution_wire::termination)
        .unwrap_or_else(|| json!({"kind":"running"}));
    let diagnostics = collect_diagnostics(
        input.machine,
        input.terminal,
        input.warnings,
        (input.profile, input.source),
    );
    let mut fields = serde_json::Map::with_capacity(7);
    fields.insert("events".to_owned(), Value::Array(events));
    fields.insert(
        "output".to_owned(),
        Value::String(machine_output(input.machine).to_owned()),
    );
    fields.insert("termination".to_owned(), termination);
    insert_advance_metadata(&mut fields, input.machine, &diagnostics);
    Value::Object(fields)
}

fn insert_advance_metadata(
    fields: &mut serde_json::Map<String, Value>,
    machine: &pseudolearn_vm::Machine<'_>,
    diagnostics: &[crate::ApiDiagnostic],
) {
    let error_ranges = machine_error_ranges(machine)
        .iter()
        .map(|(start, end)| Value::Array(vec![Value::from(*start), Value::from(*end)]))
        .collect();
    let diagnostics_value = if diagnostics.is_empty() {
        Value::Array(Vec::new())
    } else {
        serde_json::to_value(diagnostics).unwrap_or_else(|_| Value::Array(Vec::new()))
    };
    fields.insert(
        "exit_code".to_owned(),
        Value::from(machine_exit_code(machine)),
    );
    fields.insert("error_ranges".to_owned(), Value::Array(error_ranges));
    fields.insert(
        "inputs_consumed".to_owned(),
        Value::from(machine.input_consumed_count()),
    );
    fields.insert("diagnostics".to_owned(), diagnostics_value);
}

impl ExecutionResource {
    pub(super) fn tip_response(&self) -> Value {
        let mut response = advance_response(AdvanceResponseInput {
            machine: &self.machine,
            start: 0,
            terminal: self.terminal.as_ref(),
            profile: &self.profile,
            warnings: &self.warnings,
            sources: &self.sources,
            source: self.source,
        });
        if let Some(request) = &self.pending_input
            && let Some(fields) = response.as_object_mut()
        {
            fields.insert("pending_input".to_owned(), request.to_value());
        }
        response
    }

    pub(super) fn add_effect_observation(
        &mut self,
        response: &mut Value,
        tape_start: Option<usize>,
    ) {
        let window_start = tape_start.map(|requested| self.unchanged_tape_prefix(requested));
        self.remember_delivered_tape();
        let Some(fields) = response.as_object_mut() else {
            return;
        };
        let tape = self.effects.tape();
        fields.insert(
            "effect_tape".to_owned(),
            window_start.map_or_else(
                || crate::tape_wire::tape_to_value(tape),
                |start| crate::tape_wire::tape_window_to_value(tape, start),
            ),
        );
        if let Some(start) = window_start {
            fields.insert("effect_tape_from".to_owned(), json!(start));
        }
        if let Some(pending) = self.pending_host_value() {
            fields.insert("pending_effect".to_owned(), pending);
        }
        if let Some(list) = self.concurrent_pending_effects() {
            fields.insert("pending_effects".to_owned(), list);
        }
        fields.insert(
            "host_observation".to_owned(),
            json!({"calls":self.host.calls,"open_resources":self.host.live_resource_count()}),
        );
    }
}
