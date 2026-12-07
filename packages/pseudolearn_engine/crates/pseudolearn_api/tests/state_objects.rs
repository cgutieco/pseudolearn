use pseudolearn_api::{ApiSession, ExecuteRequest, ExecuteResponse, execute_program};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const COUNTER: &str = "Clase C\nPublico Definir valor Como Entero;\nFinClase\n";
const LOOP: &str = "Algoritmo P\nPara i <- 1 Hasta 3 Con Paso 1 Hacer\nDimension a[2] Como Entero;\na[0] <- i;\nFinPara\nEscribir 1;\nFinAlgoritmo\n";
const CHANNEL: &str = "Algoritmo P\nDefinir buzon Como Canal<Inmutable<Vector<Entero>>> <- Canal(1);\nDefinir valores Como Vector<Entero> <- Vector();\nvalores.Agregar(7);\nAguardar buzon.Enviar(Instantanea(valores));\nEscribir 1;\nFinAlgoritmo\n";

struct Configuration {
    gc_stress: bool,
    cells: Option<u64>,
}

const PLAIN: Configuration = Configuration {
    gc_stress: false,
    cells: None,
};

fn run(program: &str, state_at: Option<usize>, configuration: &Configuration) -> ExecuteResponse {
    let mut request = ExecuteRequest {
        program: program.to_owned(),
        observe: "events".to_owned(),
        state_at,
        gc_stress: configuration.gc_stress,
        ..ExecuteRequest::default()
    };
    request.limits.cells = configuration.cells;
    execute_program(&request)
}

fn state(program: &str, event: usize, configuration: &Configuration) -> Result<Value, String> {
    run(program, Some(event), configuration)
        .state_at
        .ok_or_else(|| format!("missing state at event {event}"))
}

fn serialized_states(program: &str, configuration: &Configuration) -> Result<Vec<String>, String> {
    let events = run(program, None, &PLAIN).events.len();
    (0..events)
        .map(|event| {
            let view = state(program, event, configuration)?;
            serde_json::to_string(&view).map_err(|error| error.to_string())
        })
        .collect()
}

fn object_keys(view: &Value) -> Vec<String> {
    view.get("objetos")
        .and_then(Value::as_object)
        .map(|objects| objects.keys().cloned().collect())
        .unwrap_or_default()
}

fn published_references(value: &Value, found: &mut BTreeSet<String>) {
    let mut pending = vec![value];
    while let Some(current) = pending.pop() {
        match current {
            Value::Object(fields) => {
                if let Some(Value::Number(identity)) = fields.get("ref") {
                    found.insert(identity.to_string());
                }
                pending.extend(fields.values());
            }
            Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
}

fn assert_closed(view: &Value) {
    let mut referenced = BTreeSet::new();
    published_references(view, &mut referenced);
    let keys: BTreeSet<String> = object_keys(view).into_iter().collect();
    assert_eq!(referenced, keys, "{view}");
}

#[test]
fn an_abandoned_object_is_not_listed_although_its_memory_was_not_reclaimed() -> Result<(), String> {
    let program = format!(
        "{COUNTER}Algoritmo P\nDefinir c Como C <- Nuevo C();\nc <- Nuevo C();\nEscribir 1;\nFinAlgoritmo\n"
    );
    assert_eq!(
        state(&program, 3, &PLAIN)?,
        json!({"marcos":[{"unidad":"P","variables":{"c":{"ref":2}}}],
            "objetos":{"2":{"clase":"C","campos":{"valor":{"sin_valor":true}}}}})
    );
    Ok(())
}

#[test]
fn the_view_does_not_depend_on_reclamation_nor_on_the_cell_budget() -> Result<(), String> {
    let expected = serialized_states(LOOP, &PLAIN)?;
    for configuration in [
        Configuration {
            gc_stress: true,
            cells: None,
        },
        Configuration {
            gc_stress: false,
            cells: Some(4),
        },
    ] {
        assert_eq!(serialized_states(LOOP, &configuration)?, expected);
    }
    let view = state(LOOP, 10, &PLAIN)?;
    assert_eq!(object_keys(&view), ["2"]);
    assert_eq!(object_keys(&state(LOOP, 17, &PLAIN)?), Vec::<String>::new());
    Ok(())
}

#[test]
fn keys_follow_increasing_identity_even_when_reclaimed_addresses_are_reused() -> Result<(), String>
{
    let program = format!(
        "{COUNTER}Algoritmo P\nDefinir primero Como C <- Nuevo C();\nprimero <- Nuevo C();\nDefinir segundo Como C <- Nuevo C();\nEscribir 1;\nFinAlgoritmo\n"
    );
    let stressed = Configuration {
        gc_stress: true,
        cells: None,
    };
    assert_eq!(
        serialized_states(&program, &stressed)?,
        serialized_states(&program, &PLAIN)?
    );
    assert_eq!(object_keys(&state(&program, 6, &stressed)?), ["2", "3"]);
    Ok(())
}

#[test]
fn an_element_retained_only_by_a_channel_is_not_listed() -> Result<(), String> {
    let view = state(CHANNEL, 10, &PLAIN)?;
    assert_eq!(
        view.pointer("/marcos/0/variables/buzon/canal/en_cola"),
        Some(&json!(1))
    );
    assert_eq!(object_keys(&view), ["2"]);
    assert_closed(&view);
    Ok(())
}

#[test]
fn every_listed_object_is_reached_by_a_published_reference_and_vice_versa() -> Result<(), String> {
    let programs = [
        LOOP.to_owned(),
        CHANNEL.to_owned(),
        "Clase Nodo\nPublico Definir siguiente Como Nodo;\nFinClase\nAlgoritmo P\nDefinir n Como Nodo <- Nuevo Nodo();\nn.siguiente <- n;\nn <- Nuevo Nodo();\nEscribir 1;\nFinAlgoritmo\n".to_owned(),
        format!("{COUNTER}Algoritmo P\nDefinir lista Como Vector<C> <- Vector();\nlista.Agregar(Nuevo C());\nlista.Agregar(Nuevo C());\nlista.Eliminar(0);\nEscribir lista.Longitud();\nFinAlgoritmo\n"),
        format!("{COUNTER}Algoritmo P\nDefinir tabla Como Diccionario<Cadena, C> <- Diccionario();\ntabla[\"a\"] <- Nuevo C();\ntabla[\"a\"] <- Nuevo C();\nEscribir 1;\nFinAlgoritmo\n"),
        format!("{COUNTER}Algoritmo P\nDimension celdas[2] Como C;\nceldas[0] <- Nuevo C();\nceldas[0] <- Nuevo C();\nceldas[1] <- celdas[0];\nEscribir 1;\nFinAlgoritmo\n"),
    ];
    for program in programs {
        let response = run(&program, None, &PLAIN);
        assert_eq!(
            response.termination,
            json!({"kind":"completed"}),
            "{program}"
        );
        for event in 0..response.events.len() {
            assert_closed(&state(&program, event, &PLAIN)?);
        }
    }
    Ok(())
}

#[test]
fn a_method_frame_keeps_its_receiver_object_listed() -> Result<(), String> {
    let program = "Clase C\nPublico Definir valor Como Entero;\nMetodo poner(cantidad Como Entero)\nEste.valor <- cantidad;\nFinMetodo\nFinClase\nAlgoritmo P\nDefinir c Como C <- Nuevo C();\nc.poner(4);\nc <- Nuevo C();\nEscribir 1;\nFinAlgoritmo\n";
    let view = state(program, 5, &PLAIN)?;
    assert_eq!(view.pointer("/marcos/1/receptor"), Some(&json!({"ref":1})));
    assert_eq!(object_keys(&view), ["1"]);
    assert_closed(&view);
    Ok(())
}

#[test]
fn an_empty_program_and_an_out_of_range_event_publish_no_objects() -> Result<(), String> {
    let program = "Algoritmo P\nFinAlgoritmo\n";
    assert!(run(program, Some(0), &PLAIN).state_at.is_none());
    assert!(run(LOOP, Some(1000), &PLAIN).state_at.is_none());
    assert_eq!(object_keys(&state(LOOP, 0, &PLAIN)?), Vec::<String>::new());
    Ok(())
}

fn finished_session(program: &str) -> Result<(ApiSession, Value), String> {
    let mut session = ApiSession::default();
    let analysis = session
        .call("create_analysis", &json!({"program":program}))
        .pointer("/value/resource")
        .cloned()
        .ok_or("missing analysis")?;
    let execution = session
        .call("start", &json!({"analysis":analysis}))
        .pointer("/value/resource")
        .cloned()
        .ok_or("missing execution")?;
    session.call("advance", &json!({"resource":execution,"batch_size":4096}));
    Ok((session, execution))
}

#[test]
fn a_past_event_queried_after_the_end_matches_the_view_delivered_at_that_moment()
-> Result<(), String> {
    let (mut session, execution) = finished_session(LOOP)?;
    for (event, expected) in serialized_states(LOOP, &PLAIN)?.iter().enumerate() {
        let queried = session.call("query_state", &json!({"resource":execution,"event":event}));
        let value = queried.get("value").ok_or(format!("{queried}"))?;
        let text = serde_json::to_string(value).map_err(|error| error.to_string())?;
        assert_eq!(&text, expected, "event {event}");
    }
    Ok(())
}

#[test]
fn an_object_held_only_by_a_waiting_task_is_not_listed_while_another_task_runs()
-> Result<(), String> {
    let program = "SubProceso Suspendible Work()\nEscribir 1;\nFinSubProceso\nAlgoritmo P\nDimension values[5] Como Entero;\nTareas\nLanzar Work();\nFinTareas\nEscribir 2;\nFinAlgoritmo\n";
    let events = run(program, None, &PLAIN).events;
    let entered = |line: u64| {
        events
            .iter()
            .position(|event| {
                event.get("class") == Some(&json!("statement_entered"))
                    && event.get("line") == Some(&json!(line))
            })
            .ok_or(format!("missing statement at line {line}"))
    };
    let child = state(program, entered(2)?, &PLAIN)?;
    assert!(child.get("tareas").is_some(), "{child}");
    assert_eq!(object_keys(&child), Vec::<String>::new());
    let root = state(program, entered(9)?, &PLAIN)?;
    assert_eq!(object_keys(&root), ["1"]);
    assert_closed(&root);
    Ok(())
}

const RETARGETED_FIELD: &str = "Clase C\nPublico Definir valor Como Entero;\nFinClase\nSubProceso cambiar(c Como C Por Referencia, v Como Entero Por Referencia)\nc <- Nuevo C();\nv <- 5;\nFinSubProceso\nAlgoritmo P\nDefinir c Como C <- Nuevo C();\ncambiar(c, c.valor);\nEscribir 1;\nFinAlgoritmo\n";

#[test]
fn a_reference_parameter_keeps_the_owner_of_its_field_listed() -> Result<(), String> {
    let response = run(RETARGETED_FIELD, None, &PLAIN);
    assert_eq!(response.termination, json!({"kind":"completed"}));
    let entered = response
        .events
        .iter()
        .position(|event| {
            event.get("class") == Some(&json!("statement_entered"))
                && event.get("line") == Some(&json!(6))
        })
        .ok_or("missing field assignment")?;
    let view = state(RETARGETED_FIELD, entered, &PLAIN)?;
    assert_eq!(
        view.pointer("/marcos/0/variables/c"),
        Some(&json!({"ref":2}))
    );
    assert_eq!(object_keys(&view), ["1", "2"], "{view}");
    assert_closed(&view);
    Ok(())
}

#[test]
fn a_reference_parameter_to_a_variable_adds_no_object() -> Result<(), String> {
    let program = "SubProceso inc(v Como Entero Por Referencia)\nv <- v + 1;\nFinSubProceso\nAlgoritmo P\nDefinir x Como Entero <- 0;\ninc(x);\nEscribir x;\nFinAlgoritmo\n";
    let response = run(program, None, &PLAIN);
    assert_eq!(response.termination, json!({"kind":"completed"}));
    for event in 0..response.events.len() {
        assert_eq!(
            object_keys(&state(program, event, &PLAIN)?),
            Vec::<String>::new()
        );
    }
    Ok(())
}
