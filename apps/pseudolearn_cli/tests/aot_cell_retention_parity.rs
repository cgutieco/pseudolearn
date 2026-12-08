#![forbid(unsafe_code)]

use pseudolearn_api::ApiSession;
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

const U1_PROGRAM: &str = "\
Algoritmo Main
Definir indice Como Entero <- 0;
Mientras indice < 5 Hacer
Escribir Longitud(AMayusculas(\"abcdefgh\"));
indice <- indice + 1;
FinMientras
FinAlgoritmo
";

const MAIN_JSON_LOOP: &str = "\
Algoritmo Main
Definir indice Como Entero <- 0;
Definir total Como Entero <- 0;
Mientras indice < 5 Hacer
Definir objeto Como ValorJson <- ObjetoJson();
objeto <- objeto.ConCampo(\"clave\", JsonCadena(\"valor\"));
total <- total + Longitud(TextoJson(objeto));
indice <- indice + 1;
FinMientras
Escribir total;
FinAlgoritmo
";

const SUBPROCESS_JSON_LOOP: &str = "\
SubProceso Contar(total Como Entero Por Referencia)
Definir indice Como Entero <- 0;
Mientras indice < 5 Hacer
Definir objeto Como ValorJson <- ObjetoJson();
objeto <- objeto.ConCampo(\"clave\", JsonCadena(\"valor\"));
total <- total + Longitud(TextoJson(objeto));
indice <- indice + 1;
FinMientras
FinSubProceso

Algoritmo Main
Definir total Como Entero <- 0;
Contar(total);
Escribir total;
FinAlgoritmo
";

fn run_engine(request: &Value) -> Result<Value, String> {
    let response = ApiSession::default().call(
        "record",
        &json!({"request": request, "options": {"capture_states": false, "batch_size": 10000}}),
    );
    response
        .get("value")
        .cloned()
        .ok_or_else(|| format!("engine rejected request: {response}"))
}

fn run_native(request: &Value) -> Result<Value, String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_pseudo"))
        .args(["--see-adapter", "aot"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(mut pipe) = child.stdin.take() {
        writeln!(pipe, "{request}").map_err(|error| error.to_string())?;
        writeln!(pipe, "{}", json!({"kind": "shutdown"})).map_err(|error| error.to_string())?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| value.get("kind").and_then(Value::as_str) == Some("execute"))
        .ok_or_else(|| "missing execute response".to_owned())
}

fn make_request(program: &str, cells: Option<u64>) -> Value {
    let mut base = json!({
        "kind": "execute",
        "program": program,
        "profile": "es",
        "seed": 42,
        "observe": "none"
    });
    if let (Some(limit), Some(object)) = (cells, base.as_object_mut()) {
        object.insert("limits".to_owned(), json!({"cells": limit}));
    }
    base
}

#[test]
fn native_u1_keeps_exact_ten_cell_retention_threshold() -> Result<(), String> {
    let failing = run_native(&make_request(U1_PROGRAM, Some(9)))?;
    assert_eq!(
        failing.pointer("/termination/code"),
        Some(&json!("cellLimitExceeded")),
        "{failing}"
    );
    let passing = run_native(&make_request(U1_PROGRAM, Some(10)))?;
    assert_eq!(
        passing.get("output"),
        Some(&json!("8\n8\n8\n8\n8\n")),
        "{passing}"
    );
    assert_eq!(
        passing.pointer("/termination/kind"),
        Some(&json!("completed")),
        "{passing}"
    );
    Ok(())
}

#[test]
fn main_and_subprocess_json_loops_match_engine_output() -> Result<(), String> {
    for program in [MAIN_JSON_LOOP, SUBPROCESS_JSON_LOOP] {
        let request = make_request(program, None);
        let vm = run_engine(&request)?;
        let native = run_native(&request)?;
        assert_eq!(native.get("output"), vm.get("output"), "{native}");
        assert_eq!(
            native.pointer("/termination/kind"),
            Some(&json!("completed")),
            "{native}"
        );
    }
    Ok(())
}
