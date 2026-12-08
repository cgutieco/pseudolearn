use pseudolearn_api::ApiSession;
use serde_json::{Value, json};

fn start_execution(
    session: &mut ApiSession,
    program: &str,
    inputs: &[&str],
    single_step: bool,
) -> Result<Value, String> {
    let request = json!({
        "program": program,
        "profile": "es",
        "seed": 7,
        "inputs": inputs,
        "host": {},
    });
    let analysis = session.call("create_analysis", &request);
    let analysis_id = analysis
        .pointer("/value/resource")
        .cloned()
        .ok_or_else(|| format!("missing analysis: {analysis}"))?;
    let mut start_arguments = request;
    if let Some(fields) = start_arguments.as_object_mut() {
        fields.insert("analysis".to_owned(), analysis_id.clone());
    }
    let started = session.call("start", &start_arguments);
    let execution = started.pointer("/value/resource").cloned().ok_or_else(|| {
        let report = session.call("analysis", &json!({"resource": analysis_id}));
        format!("missing execution: {started}; analysis: {report}")
    })?;
    if single_step {
        let configured = session.call(
            "debug_configure",
            &json!({"resource": execution, "breakpoints": [], "stop_on_entry": false}),
        );
        if configured.get("value").is_none() {
            return Err(format!("debug_configure failed: {configured}"));
        }
    }
    Ok(execution)
}

fn collect_advances(
    program: &str,
    inputs: &[&str],
    batch_size: usize,
    single_step: bool,
) -> Result<Vec<String>, String> {
    let mut session = ApiSession::default();
    let execution = start_execution(&mut session, program, inputs, single_step)?;
    let mut steps = Vec::new();
    loop {
        let response = session.call(
            "advance",
            &json!({"resource": execution, "batch_size": batch_size}),
        );
        let mut value = response
            .get("value")
            .cloned()
            .ok_or_else(|| format!("advance failed: {response}"))?;
        if let Some(fields) = value.as_object_mut() {
            fields.remove("debug");
        }
        let termination = value
            .pointer("/termination/kind")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        steps.push(serde_json::to_string(&value).map_err(|error| error.to_string())?);
        if termination != "running" {
            return Ok(steps);
        }
    }
}

#[test]
fn bulk_driver_matches_single_step_byte_for_byte_across_batch_sizes() -> Result<(), String> {
    let task_program = "\
SubProceso Suspendible Trabajador(valor Como Entero) Como Entero
Escribir \"t-\", valor;
Retornar valor * 2;
FinSubProceso
SubProceso Probe() Como Resultado<Entero, ErrorES>
Definir con Como Consola <- Propagar SolicitarConsola();
Definir n Como Entero <- Propagar con.EscribirError(\"e\\n\");
Retornar Exito(n);
FinSubProceso
Algoritmo Principal
Definir linea Como Cadena <- \"\";
Leer linea;
Escribir \"in-\", linea;
Segun Probe() Hacer
Exito(total): Escribir \"err=\", total;
Error(problema): Escribir problema.Codigo;
FinSegun
Tareas
Definir a Como Tarea<Entero> <- Lanzar Trabajador(1);
Definir b Como Tarea<Entero> <- Lanzar Trabajador(2);
Escribir Aguardar a, \",\", Aguardar b;
FinTareas
FinAlgoritmo
";
    for batch_size in [1usize, 7, 4096] {
        let bulk = collect_advances(task_program, &["dato"], batch_size, false)?;
        let single = collect_advances(task_program, &["dato"], batch_size, true)?;
        assert_eq!(bulk, single, "mismatch at batch_size={batch_size}");
    }
    Ok(())
}

fn execute_pair_fast_vs_probed(
    program: &str,
    cells: Option<u64>,
    depth: Option<usize>,
) -> (
    pseudolearn_api::ExecuteResponse,
    pseudolearn_api::ExecuteResponse,
) {
    let mut fast_request = pseudolearn_api::ExecuteRequest {
        program: program.to_owned(),
        seed: 7,
        host: Some(json!({})),
        ..Default::default()
    };
    fast_request.limits.cells = cells;
    fast_request.limits.depth = depth;
    let mut probed_request = fast_request.clone();
    probed_request.cancel_at_statement = Some(1_000_000);
    (
        pseudolearn_api::execute_program(&fast_request),
        pseudolearn_api::execute_program(&probed_request),
    )
}

#[test]
fn hosted_fast_twin_matches_probed_across_effects_and_traps() {
    let cases = [
        (
            "SubProceso P() Como Resultado<Entero, ErrorES>\nDefinir con Como Consola <- Propagar SolicitarConsola();\nEscribir \"hola\";\nDefinir n Como Entero <- Propagar con.EscribirError(\"err\\n\");\nRetornar Exito(n);\nFinSubProceso\nAlgoritmo M\nSegun P() Hacer\nExito(v): Escribir v;\nError(p): Escribir p.Codigo;\nFinSegun\nFinAlgoritmo\n",
            None,
            None,
        ),
        (
            "Algoritmo Division\nEscribir 1 div 0;\nFinAlgoritmo\n",
            None,
            None,
        ),
        (
            "Algoritmo Celdas\nDimension valores[100] Como Entero;\nEscribir valores[1];\nFinAlgoritmo\n",
            Some(10),
            None,
        ),
        (
            "SubProceso F(n Como Entero)\nF(n + 1);\nFinSubProceso\nAlgoritmo Prof\nF(0);\nFinAlgoritmo\n",
            None,
            Some(4),
        ),
    ];
    for (program, cells, depth) in cases {
        let (fast, probed) = execute_pair_fast_vs_probed(program, cells, depth);
        assert_eq!(fast.output, probed.output);
        assert_eq!(fast.termination, probed.termination);
        assert_eq!(fast.diagnostics, probed.diagnostics);
        assert_eq!(fast.inputs_consumed, probed.inputs_consumed);
        assert_eq!(fast.effect_tape, probed.effect_tape);
    }

    let mut statement_request = pseudolearn_api::ExecuteRequest {
        program: "Algoritmo Pasos\nDefinir i Como Entero;\nPara i <- 1 Hasta 20 Con Paso 1 Hacer\nEscribir i;\nFinPara\nFinAlgoritmo\n".to_owned(),
        ..Default::default()
    };
    statement_request.limits.statements = Some(5);
    let statement_response = pseudolearn_api::execute_program(&statement_request);
    assert_eq!(
        statement_response.termination,
        json!({"kind": "limit_reached", "limit": "statements"})
    );
}

#[test]
fn json_build_and_dictionary_mutations_survive_automatic_collection() {
    let program = "\
Registro Item
Definir id Como Entero;
Definir title Como Cadena;
Definir body Como Cadena;
FinRegistro

SubProceso BuildJson(entry Como Item) Como Cadena
Definir doc Como ValorJson <- ObjetoJson();
doc <- doc.ConCampo(\"id\", JsonEntero(entry.id));
doc <- doc.ConCampo(\"title\", JsonCadena(entry.title));
doc <- doc.ConCampo(\"body\", JsonCadena(entry.body));
Retornar TextoJson(doc);
FinSubProceso

Algoritmo JsonDictGc
Definir items Como Diccionario<Entero, Item> <- Diccionario();
Definir i Como Entero;
Definir total Como Entero <- 0;
Para i <- 0 Hasta 9 Hacer
items[i] <- Item(i, \"Title \" + ATexto(i), \"Payload text repeated enough to cross collection threshold cleanly\");
FinPara
Para i <- 0 Hasta 49 Hacer
Definir key Como Entero <- i mod 10;
Segun items.Buscar(key) Hacer
Algo(found):
Definir updated Como Item <- found;
updated.title <- \"Edited \" + ATexto(i);
items[key] <- updated;
total <- total + Longitud(BuildJson(updated));
Nada:
FinSegun
FinPara
Escribir items.Longitud(), \":\", total;
FinAlgoritmo
";
    let (fast, probed) = execute_pair_fast_vs_probed(program, None, None);
    assert_eq!(fast.termination, json!({"kind": "completed"}));
    assert_eq!(fast.termination, probed.termination);
    assert_eq!(fast.output, probed.output);
    assert!(fast.output.starts_with("10:"));
}
