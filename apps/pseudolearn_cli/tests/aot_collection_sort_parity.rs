#![forbid(unsafe_code)]

use pseudolearn_api::ApiSession;
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

const NATURAL_SORT_CASES: &str = "\
Algoritmo Main
Definir vacio Como Vector de Entero <- Vector de Entero[];
vacio.Ordenar();
Escribir vacio.Longitud();
Definir uno Como Vector de Entero <- Vector de Entero[7];
uno.Ordenar();
Escribir uno[0];
Definir ordenado Como Vector de Entero <- Vector de Entero[1, 2, 3, 4];
ordenado.Ordenar();
Escribir ordenado[0], \":\", ordenado[3];
Definir inverso Como Vector de Entero <- Vector de Entero[4, 3, 2, 1];
inverso.Ordenar();
Escribir inverso[0], \":\", inverso[3];
Definir iguales Como Vector de Entero <- Vector de Entero[5, 5, 5, 5];
iguales.Ordenar();
Escribir iguales[0], \":\", iguales[3];
Definir reales Como Vector de Real <- Vector de Real[0.0, -0.0, 1.0];
reales.Ordenar();
Escribir reales[0], \":\", reales[1], \":\", reales[2];
FinAlgoritmo
";

const STABLE_RECORD_SORT: &str = "\
Registro Par
clave Como Entero;
orden Como Entero;
FinRegistro

Funcion Comparar(a Como Par, b Como Par) Como Entero
Devolver a.clave - b.clave;
FinFuncion

Algoritmo Main
Definir lista Como Vector de Par <- Vector de Par[];
lista.Agregar(Par(2, 1));
lista.Agregar(Par(1, 2));
lista.Agregar(Par(2, 3));
lista.Agregar(Par(1, 4));
lista.Ordenar(Comparar);
Escribir lista[0].clave, \":\", lista[0].orden, \",\", lista[1].clave, \":\", lista[1].orden;
Escribir lista[2].clave, \":\", lista[2].orden, \",\", lista[3].clave, \":\", lista[3].orden;
FinAlgoritmo
";

const SORT_CELL_THRESHOLD: &str = "\
Algoritmo Main
Definir lista Como Vector de Entero <- Vector de Entero[];
Definir indice Como Entero <- 0;
Mientras indice < 1000 Hacer
lista.Agregar(1000 - indice);
indice <- indice + 1;
FinMientras
lista.Ordenar();
Escribir lista[0], \":\", lista[999];
FinAlgoritmo
";

const CONCURRENT_MODIFICATION: &str = "\
Funcion Comparar(a Como Entero, b Como Entero) Como Entero
Devolver a - b;
FinFuncion

Algoritmo Main
Definir lista Como Vector de Entero <- Vector de Entero[3, 1, 2];
Definir mutador Como Funcion(Entero, Entero) Como Entero <- Funcion(a Como Entero, b Como Entero) Como Entero
lista[0] <- 9;
Devolver a - b;
FinFuncion;
lista.Ordenar(mutador);
FinAlgoritmo
";

const INCONSISTENT_COMPARATOR: &str = "\
Algoritmo Main
Definir estado Como Entero <- 0;
Definir lista Como Vector de Entero <- Vector de Entero[5, 2, 8, 1, 9, 3, 7, 4, 6];
Definir raro Como Funcion(Entero, Entero) Como Entero <- Funcion(a Como Entero, b Como Entero) Como Entero
estado <- estado + 1;
Si estado MOD 2 = 0 Entonces
Devolver a - b;
SiNo
Devolver b - a;
FinSi
FinFuncion;
lista.Ordenar(raro);
Escribir lista[0], \":\", lista[4], \":\", lista[8];
FinAlgoritmo
";

const SORT_DEPTH_WRAPPER: &str = "\
SubProceso Ordena(lista Por Referencia Como Vector de Entero)
lista.Ordenar();
FinSubProceso

Algoritmo Main
Definir lista Como Vector de Entero <- Vector de Entero[3, 1, 2];
Ordena(lista);
Escribir lista[0];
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

fn make_request(program: &str, limits: Option<Value>) -> Value {
    let mut base = json!({
        "kind": "execute",
        "program": program,
        "profile": "es",
        "seed": 42,
        "observe": "none"
    });
    if let (Some(extra), Some(object)) = (limits, base.as_object_mut()) {
        object.insert("limits".to_owned(), extra);
    }
    base
}

#[test]
fn natural_sort_and_stable_records_match_between_vm_and_native() -> Result<(), String> {
    for (program, expected) in [
        (NATURAL_SORT_CASES, "0\n7\n1:4\n1:4\n5:5\n0.0:-0.0:1.0\n"),
        (STABLE_RECORD_SORT, "1:2,1:4\n2:1,2:3\n"),
    ] {
        let request = make_request(program, None);
        let vm = run_engine(&request)?;
        let native = run_native(&request)?;
        assert_eq!(vm.get("output"), Some(&json!(expected)), "{vm}");
        assert_eq!(native.get("output"), vm.get("output"), "{native}");
        assert_eq!(native.get("termination"), vm.get("termination"), "{native}");
    }
    Ok(())
}

#[test]
fn sort_cell_threshold_matches_between_vm_and_native() -> Result<(), String> {
    let failing = make_request(SORT_CELL_THRESHOLD, Some(json!({"cells": 3002})));
    let vm_fail = run_engine(&failing)?;
    let native_fail = run_native(&failing)?;
    assert_eq!(
        vm_fail.pointer("/termination/kind"),
        Some(&json!("runtimeError")),
        "{vm_fail}"
    );
    assert_eq!(
        native_fail.get("termination"),
        vm_fail.get("termination"),
        "{native_fail}"
    );
    let passing = make_request(SORT_CELL_THRESHOLD, Some(json!({"cells": 3003})));
    let vm_ok = run_engine(&passing)?;
    let native_ok = run_native(&passing)?;
    assert_eq!(vm_ok.get("output"), Some(&json!("1:1000\n")), "{vm_ok}");
    assert_eq!(native_ok.get("output"), vm_ok.get("output"), "{native_ok}");
    assert_eq!(
        native_ok.get("termination"),
        vm_ok.get("termination"),
        "{native_ok}"
    );
    Ok(())
}

#[test]
fn concurrent_modification_and_inconsistent_comparator_match() -> Result<(), String> {
    let concurrent = make_request(CONCURRENT_MODIFICATION, None);
    let vm_failure = run_engine(&concurrent)?;
    let native_failure = run_native(&concurrent)?;
    assert_eq!(
        vm_failure.pointer("/termination/kind"),
        Some(&json!("runtimeError")),
        "{vm_failure}"
    );
    assert_eq!(
        native_failure.get("termination"),
        vm_failure.get("termination"),
        "{native_failure}"
    );
    let inconsistent = make_request(INCONSISTENT_COMPARATOR, None);
    let vm_inconsistent = run_engine(&inconsistent)?;
    let native_inconsistent = run_native(&inconsistent)?;
    assert_eq!(
        native_inconsistent.get("output"),
        vm_inconsistent.get("output"),
        "{native_inconsistent}"
    );
    assert_eq!(
        native_inconsistent.get("termination"),
        vm_inconsistent.get("termination"),
        "{native_inconsistent}"
    );
    Ok(())
}

#[test]
fn native_sort_wrapper_consumes_one_call_depth_frame() -> Result<(), String> {
    let request = make_request(SORT_DEPTH_WRAPPER, Some(json!({"depth": 2})));
    let vm = run_engine(&request)?;
    let native = run_native(&request)?;
    assert_eq!(
        vm.pointer("/termination/kind"),
        Some(&json!("completed")),
        "{vm}"
    );
    assert_eq!(
        native.pointer("/termination/code"),
        Some(&json!("recursionDepthExceeded")),
        "{native}"
    );
    Ok(())
}
