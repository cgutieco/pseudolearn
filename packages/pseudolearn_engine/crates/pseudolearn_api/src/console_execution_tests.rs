use super::{ConsoleExecution, ConsoleTermination};
use crate::{ApiDiagnostic, ApiSession, ExecuteRequest, ExecutionLimits};
use serde_json::{Value, json};

type SessionOutcome = (String, Vec<(usize, usize)>, Vec<ApiDiagnostic>, u8, Value);
type ConsoleOutcome = (String, Vec<(usize, usize)>, Vec<ApiDiagnostic>, u8, Vec<u8>);

fn run_with_api_session(
    request: &ExecuteRequest,
    batch_size: usize,
    inputs: &[&str],
) -> SessionOutcome {
    let mut session = ApiSession::default();
    let analysis = session.call(
        "create_analysis",
        &serde_json::to_value(request).unwrap_or(Value::Null),
    );
    let analysis_resource = analysis
        .pointer("/value/resource")
        .cloned()
        .unwrap_or(Value::Null);
    let mut start = serde_json::to_value(request).unwrap_or(Value::Null);
    if let Some(fields) = start.as_object_mut() {
        fields.insert("analysis".to_owned(), analysis_resource);
    }
    let started = session.call("start", &start);
    let resource = started
        .pointer("/value/resource")
        .cloned()
        .unwrap_or(Value::Null);
    drive_api_session(&mut session, &resource, batch_size, inputs)
}

fn drive_api_session(
    session: &mut ApiSession,
    resource: &Value,
    batch_size: usize,
    inputs: &[&str],
) -> SessionOutcome {
    let mut input_cursor = 0usize;
    loop {
        let answer = session.call(
            "advance",
            &json!({"resource": resource, "batch_size": batch_size}),
        );
        let response = answer.get("value").cloned().unwrap_or(Value::Null);
        match response
            .pointer("/termination/kind")
            .and_then(Value::as_str)
        {
            Some("running") => {}
            Some("awaiting_effect") => {
                let effect = response
                    .get("pending_effect")
                    .cloned()
                    .unwrap_or(Value::Null);
                let seq = effect
                    .get("effect_seq")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let reply = mock_effect_reply(&effect);
                session.call(
                    "effect_result",
                    &json!({"resource": resource, "effect_seq": seq, "result": reply}),
                );
            }
            Some("awaiting_input") => {
                let Some(text) = inputs.get(input_cursor) else {
                    return finish_session_tuple(&response);
                };
                input_cursor = input_cursor.saturating_add(1);
                let mut payload = response
                    .get("pending_input")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                if let Some(fields) = payload.as_object_mut() {
                    fields.insert("resource".to_owned(), resource.clone());
                    fields.insert("text".to_owned(), json!(text));
                }
                session.call("input", &payload);
            }
            _ => return finish_session_tuple(&response),
        }
    }
}

fn parse_error_ranges(response: &Value) -> Vec<(usize, usize)> {
    response
        .get("error_ranges")
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(|pair| {
                    let bounds = pair.as_array()?;
                    Some((
                        usize::try_from(bounds.first()?.as_u64()?).ok()?,
                        usize::try_from(bounds.get(1)?.as_u64()?).ok()?,
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn finish_session_tuple(response: &Value) -> SessionOutcome {
    let output = response
        .get("output")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let ranges = parse_error_ranges(response);
    let diagnostics: Vec<ApiDiagnostic> =
        serde_json::from_value(response.get("diagnostics").cloned().unwrap_or(json!([])))
            .unwrap_or_default();
    let completed = response
        .pointer("/termination/kind")
        .and_then(Value::as_str)
        == Some("completed");
    let code = if completed {
        response
            .get("exit_code")
            .and_then(Value::as_u64)
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or(0)
    } else {
        1
    };
    let tape = response.get("effect_tape").cloned().unwrap_or(Value::Null);
    (output, ranges, diagnostics, code, tape)
}

fn run_with_console(
    request: &ExecuteRequest,
    batch_size: usize,
    inputs: &[&str],
) -> Result<ConsoleOutcome, crate::ApiError> {
    let mut console = ConsoleExecution::start(request)?;
    let mut input_cursor = 0usize;
    loop {
        let step = console.advance(batch_size)?;
        match step.termination {
            ConsoleTermination::Running => {}
            ConsoleTermination::AwaitingEffects(effects) => {
                deliver_test_clock_replies(&mut console, effects)?;
            }
            ConsoleTermination::AwaitingInput => {
                let Some(text) = inputs.get(input_cursor) else {
                    return Ok((
                        step.output.to_owned(),
                        step.error_ranges.to_vec(),
                        console.diagnostics(),
                        1,
                        console.tape_bytes()?,
                    ));
                };
                input_cursor = input_cursor.saturating_add(1);
                console.supply_input(text)?;
            }
            ConsoleTermination::Ended {
                completed,
                exit_code,
            } => {
                let code = if completed { exit_code } else { 1 };
                return Ok((
                    step.output.to_owned(),
                    step.error_ranges.to_vec(),
                    console.diagnostics(),
                    code,
                    console.tape_bytes()?,
                ));
            }
        }
    }
}

fn mock_effect_reply(effect: &Value) -> Value {
    if let Some(capability) = effect
        .get("result_capability")
        .filter(|value| !value.is_null())
    {
        return json!({"outcome": "committed", "value": {"kind": "capability", "value": capability}});
    }
    json!({"outcome": "committed", "value": {"kind": "integer", "value": 7}})
}

fn deliver_test_clock_replies(
    console: &mut ConsoleExecution,
    effects: Vec<Value>,
) -> Result<(), crate::ApiError> {
    for effect in effects {
        let seq = effect
            .get("effect_seq")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let reply = mock_effect_reply(&effect);
        console.deliver_effect(seq, reply)?;
    }
    Ok(())
}

#[test]
fn console_execution_matches_api_session_on_io_errors_and_clock()
-> Result<(), Box<dyn std::error::Error>> {
    let request = ExecuteRequest {
        program: "SubProceso Probe() Como Resultado<Entero, ErrorES>\nDefinir con Como Consola <- Propagar SolicitarConsola();\nDefinir nombre Como Cadena <- \"\";\nLeer nombre;\nEscribir \"hola \", nombre;\nDefinir written Como Entero <- Propagar con.EscribirError(\"aviso\\n\");\nDefinir codigo Como Entero <- Propagar con.EstablecerCodigoSalida(7);\nRetornar Exito(written + codigo);\nFinSubProceso\nAlgoritmo Mix\nSegun Probe() Hacer\nExito(total): Escribir total;\nError(problema): Escribir problema.Codigo;\nFinSegun\nFinAlgoritmo\n".to_owned(),
        host: Some(json!({"detached": true})),
        ..ExecuteRequest::default()
    };
    let expected = run_with_api_session(&request, 4096, &["Ada"]);
    let actual = run_with_console(&request, 4096, &["Ada"])?;
    assert_eq!(actual.0, expected.0);
    assert_eq!(actual.1, expected.1);
    assert_eq!(actual.2, expected.2);
    assert_eq!(actual.3, expected.3);
    assert_eq!(actual.4, serde_json::to_vec(&expected.4)?);
    Ok(())
}

#[test]
fn console_execution_handles_errors_and_limits() -> Result<(), Box<dyn std::error::Error>> {
    let invalid = ExecuteRequest {
        program: "Algoritmo Malo\nEscribir no_existe;\nFinAlgoritmo\n".to_owned(),
        ..ExecuteRequest::default()
    };
    assert!(ConsoleExecution::start(&invalid).is_err());

    let div_zero = ExecuteRequest {
        program: "Algoritmo Division\nEscribir 1 div 0;\nFinAlgoritmo\n".to_owned(),
        ..ExecuteRequest::default()
    };
    assert_eq!(
        run_with_console(&div_zero, 4096, &[])?.3,
        run_with_api_session(&div_zero, 4096, &[]).3
    );

    let cell_limited = ExecuteRequest {
        program: "Algoritmo Celdas\nDimension valores[100] Como Entero;\nEscribir valores[1];\nFinAlgoritmo\n".to_owned(),
        limits: ExecutionLimits {
            cells: Some(10),
            ..ExecutionLimits::default()
        },
        ..ExecuteRequest::default()
    };
    let expected_cells = run_with_api_session(&cell_limited, 4096, &[]);
    let actual_cells = run_with_console(&cell_limited, 4096, &[])?;
    assert_eq!(actual_cells.2, expected_cells.2);
    assert_eq!(actual_cells.3, 1);
    Ok(())
}

#[test]
fn console_execution_handles_statement_limit_and_boundaries()
-> Result<(), Box<dyn std::error::Error>> {
    let statement_limited = ExecuteRequest {
        program: "Algoritmo Pasos\nDefinir i Como Entero;\nPara i <- 1 Hasta 20 Con Paso 1 Hacer\nEscribir i;\nFinPara\nFinAlgoritmo\n".to_owned(),
        limits: ExecutionLimits {
            statements: Some(5),
            ..ExecutionLimits::default()
        },
        ..ExecuteRequest::default()
    };
    let expected_statements = run_with_api_session(&statement_limited, 1, &[]);
    let actual_statements = run_with_console(&statement_limited, 1, &[])?;
    assert_eq!(actual_statements.0, expected_statements.0);
    assert_eq!(actual_statements.3, 1);

    let empty = ExecuteRequest {
        program: "Algoritmo Vacio\nFinAlgoritmo\n".to_owned(),
        ..ExecuteRequest::default()
    };
    let actual_empty = run_with_console(&empty, 1, &[])?;
    assert_eq!(actual_empty.0, "");
    assert_eq!(actual_empty.3, 0);

    let eof_input = ExecuteRequest {
        program:
            "Algoritmo Entrada\nDefinir texto Como Cadena <- \"\";\nLeer texto;\nFinAlgoritmo\n"
                .to_owned(),
        host: Some(json!({"detached": true})),
        ..ExecuteRequest::default()
    };
    let mut console = ConsoleExecution::start(&eof_input)?;
    let step = console.advance(4096)?;
    assert_eq!(step.termination, ConsoleTermination::AwaitingInput);
    Ok(())
}
