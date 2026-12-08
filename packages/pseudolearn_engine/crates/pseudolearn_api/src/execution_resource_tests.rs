use super::ExecutionResource;
use crate::ExecuteRequest;
use pseudolearn_vm::{machine_event_count, machine_events};

#[test]
fn execution_checkpoints_retain_small_deltas_and_live_machine() {
    let request = ExecuteRequest {
        program: "Algoritmo Checkpoints\nDefinir index Como Entero <- 0;\nDimension values[4096] Como Entero;\nPara index <- 1 Hasta 160 Con Paso 1 Hacer\nvalues[index] <- index;\nEscribir index;\nFinPara\nFinAlgoritmo\n".to_owned(),
        ..ExecuteRequest::default()
    };
    let execution = ExecutionResource::start(&request);
    assert!(execution.is_ok());
    let Ok(mut execution) = execution else {
        return;
    };
    let advance = execution.advance(256);
    assert!(advance.is_ok());
    let stats = execution.store.stats();
    assert!(stats.checkpoints > 1);
    assert!(stats.live_words > 4096);
    assert!(stats.last_cost.copied_slots < stats.live_words / 2);
    assert!(machine_events(&execution.machine).is_empty());
    assert!(machine_event_count(&execution.machine) >= 256);
}

#[test]
fn analysis_warnings_are_part_of_the_observed_execution_diagnostics() {
    let request = ExecuteRequest {
        program: "Algoritmo P\nDefinir x Como Entero <- 0;\nx <- 1;\nFinAlgoritmo\n".to_owned(),
        ..ExecuteRequest::default()
    };
    let execution = ExecutionResource::start(&request);
    assert!(execution.is_ok());
    let Ok(mut execution) = execution else {
        return;
    };
    let response = execution.advance(256);
    let codes: Vec<String> = response
        .ok()
        .and_then(|value| value.get("diagnostics").cloned())
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|diagnostic| diagnostic.get("code").and_then(|code| code.as_str()))
        .map(str::to_owned)
        .collect();
    assert_eq!(codes, ["variableAssignedNeverRead"]);
}

#[test]
fn advance_envelope_preserves_canonical_key_order_without_events() {
    let mut session = crate::ApiSession::default();
    let request = ExecuteRequest {
        program: "Algoritmo P\nFinAlgoritmo\n".to_owned(),
        ..ExecuteRequest::default()
    };
    let analysis = session.call(
        "create_analysis",
        &serde_json::to_value(&request).unwrap_or_default(),
    );
    let analysis_resource = analysis
        .pointer("/value/resource")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let mut start = serde_json::to_value(&request).unwrap_or_default();
    if let Some(fields) = start.as_object_mut() {
        fields.insert("analysis".to_owned(), analysis_resource);
    }
    let started = session.call("start", &start);
    let execution = started
        .pointer("/value/resource")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let advanced = session.call(
        "advance",
        &serde_json::json!({"resource": execution, "batch_size": 100}),
    );
    let serialized = serde_json::to_string(&advanced).unwrap_or_default();
    assert!(serialized.starts_with("{\"value\":{\"events\":[],\"output\":\"\",\"termination\":"));
    let keys: Vec<&str> = advanced
        .pointer("/value")
        .and_then(serde_json::Value::as_object)
        .map(|fields| fields.keys().map(String::as_str).collect())
        .unwrap_or_default();
    assert_eq!(
        keys,
        [
            "events",
            "output",
            "termination",
            "exit_code",
            "error_ranges",
            "inputs_consumed",
            "diagnostics",
            "effect_tape",
            "host_observation",
        ]
    );
}

#[test]
fn without_history_no_checkpoints_or_shadow_are_recorded_and_state_query_fails() {
    let request = ExecuteRequest {
        program: "Algoritmo SinHistoria\nDefinir i Como Entero;\nPara i <- 1 Hasta 10 Con Paso 1 Hacer\nEscribir i;\nFinPara\nFinAlgoritmo\n".to_owned(),
        host: Some(serde_json::json!({"detached": true})),
        ..ExecuteRequest::default()
    };
    let execution = ExecutionResource::start_console(&request);
    assert!(execution.is_ok());
    let Ok(mut execution) = execution else {
        return;
    };
    assert!(execution.advance_console(4096).is_ok());
    assert_eq!(execution.store.stats().checkpoints, 0);
    assert!(!execution.shadow_active());
    assert!(execution.state(0).is_err());
    assert_eq!(execution.options.twin_mode, pseudolearn_vm::TwinMode::Fast);
}
