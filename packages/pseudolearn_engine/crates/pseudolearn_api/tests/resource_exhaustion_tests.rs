use pseudolearn_api::{ExecuteRequest, ExecuteResponse, ExecutionLimits, execute_program};
use serde_json::{Value, json};

fn observed(program: &str, cells: Option<u64>) -> ExecuteResponse {
    execute_program(&ExecuteRequest {
        program: program.to_owned(),
        observe: "events".to_owned(),
        limits: ExecutionLimits {
            cells,
            ..Default::default()
        },
        ..Default::default()
    })
}

fn failure_codes(response: &ExecuteResponse) -> Vec<String> {
    response
        .events
        .iter()
        .filter(|event| event.get("class") == Some(&json!("failure")))
        .filter_map(|event| event.pointer("/data/codigo").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

fn assert_one_code_everywhere(response: &ExecuteResponse, code: &str, class: &str) {
    assert_eq!(
        response.termination,
        json!({"kind": "failed", "code": code}),
        "{response:?}"
    );
    assert_eq!(
        failure_codes(response),
        vec![code.to_owned()],
        "{response:?}"
    );
    let diagnostic = response
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.severity == "error");
    assert_eq!(
        diagnostic.map(|diagnostic| (diagnostic.code.as_str(), diagnostic.class.as_str())),
        Some((code, class)),
        "{response:?}"
    );
}

#[test]
fn exhausted_execution_resources_share_one_code_in_termination_event_and_diagnostic() {
    let response = observed(
        "Algoritmo P\nEscribir 1;\nDimension a[4611686018427387904] Como Entero;\nEscribir 2;\nFinAlgoritmo\n",
        Some(u64::MAX),
    );
    assert_eq!(response.output, "1\n");
    assert_one_code_everywhere(&response, "executionResourcesExhausted", "runtime");
}

#[test]
fn an_overflowing_cell_count_is_a_cell_limit_with_its_configured_limit() {
    let response = observed(
        "Algoritmo P\nDimension a[4294967296, 4294967296] Como Entero;\nFinAlgoritmo\n",
        None,
    );
    assert_one_code_everywhere(&response, "cellLimitExceeded", "runtime");
    let limit = response
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "cellLimitExceeded")
        .and_then(|diagnostic| diagnostic.arguments.get("limit"));
    assert_eq!(limit, Some(&json!(4_194_304)));
}

#[test]
fn the_cell_budget_is_checked_before_the_integer_mask_size() {
    let response = observed(
        "Algoritmo P\nDimension a[2, 9223372036854775807] Como Entero;\nFinAlgoritmo\n",
        None,
    );
    assert_one_code_everywhere(&response, "cellLimitExceeded", "runtime");
}

#[test]
fn a_cell_count_that_overflows_only_by_the_header_cell_exceeds_the_largest_budget() {
    let response = observed(
        "Algoritmo P\nDimension a[3, 6148914691236517205] Como Entero;\nFinAlgoritmo\n",
        Some(u64::MAX),
    );
    assert_one_code_everywhere(&response, "cellLimitExceeded", "runtime");
}

#[test]
fn an_array_that_fits_the_budget_still_completes() {
    let response = observed(
        "Algoritmo P\nDimension a[2, 3] Como Entero;\na[1, 2] <- 4;\nEscribir a[1, 2];\nFinAlgoritmo\n",
        Some(7),
    );
    assert_eq!(response.termination, json!({"kind": "completed"}));
    assert_eq!(response.output, "4\n");
}

#[test]
fn a_value_parameter_passed_by_reference_keeps_a_located_cell() {
    let response = observed(
        "SubProceso Fijar(n Como Entero Por Referencia)\nn <- n + 1;\nFinSubProceso\nSubProceso Usar(v Como Entero)\nFijar(v);\nEscribir v;\nFinSubProceso\nAlgoritmo P\nUsar(4);\nFinAlgoritmo\n",
        None,
    );
    assert_eq!(
        response.termination,
        json!({"kind": "completed"}),
        "{response:?}"
    );
    assert_eq!(response.output, "5\n");
}

fn recorded_tape_status(program: &str) -> Value {
    let request =
        json!({"program": program, "profile": "es", "limits": {"cells": u64::MAX}, "host": {}});
    pseudolearn_api::ApiSession::default()
        .call("record", &json!({"request": request}))
        .pointer("/value/effect_tape/status")
        .cloned()
        .unwrap_or(Value::Null)
}

#[test]
fn only_exhausted_resources_leave_the_tape_of_a_failure_incomplete() {
    let exhausted =
        "Algoritmo P\nEscribir 1;\nDimension a[4611686018427387904] Como Entero;\nFinAlgoritmo\n";
    let divided =
        "Algoritmo P\nDefinir zero Como Entero <- 0;\nEscribir 1 div zero;\nFinAlgoritmo\n";
    assert_eq!(recorded_tape_status(exhausted), json!("incomplete"));
    assert_eq!(recorded_tape_status(divided), json!("reproducible"));
}

fn declaring_rank(rank: usize, condition: &str) -> String {
    let extents = vec!["1"; rank].join(", ");
    format!(
        "Algoritmo P\nEscribir 1;\nSi {condition} Entonces\nDimension a[{extents}] Como Entero;\nFinSi\nEscribir 2;\nFinAlgoritmo\n"
    )
}

#[test]
fn an_executed_declaration_beyond_255_dimensions_exhausts_the_representation() {
    let response = observed(&declaring_rank(256, "1 = 1"), None);
    assert_eq!(response.output, "1\n");
    assert_one_code_everywhere(&response, "executionResourcesExhausted", "runtime");
}

#[test]
fn a_declaration_beyond_255_dimensions_that_never_runs_is_accepted() {
    let response = observed(&declaring_rank(256, "1 = 2"), None);
    assert_eq!(response.output, "1\n2\n", "{response:?}");
}

#[test]
fn an_executed_declaration_of_255_dimensions_is_created() {
    let response = observed(&declaring_rank(255, "1 = 1"), None);
    assert_eq!(response.output, "1\n2\n", "{response:?}");
}
