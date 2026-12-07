use pseudolearn_api::ApiSession;
use serde_json::{Value, json};

const NESTED: &str = "Clase C\nPublico Definir valor Como Entero;\nFinClase\nAlgoritmo P\nDefinir nombres Como Vector<Cadena> <- Vector();\nnombres.Agregar(\"a\");\nDefinir numeros Como Vector<Entero> <- Vector();\nnumeros.Agregar(1);\nDefinir grupos Como Diccionario<Cadena, Vector<C>> <- Diccionario();\nDefinir grupo Como Vector<C> <- Vector();\ngrupo.Agregar(Nuevo C());\ngrupos[\"x\"] <- grupo;\ngrupo <- Vector();\nEscribir 1;\nFinAlgoritmo\n";
const DEEP: &str = "Clase C\nPublico Definir valor Como Entero;\nFinClase\nSubProceso bajar(c Como C Por Referencia, n Como Entero)\nDefinir propio Como C <- Nuevo C();\nSi n > 0 Entonces\nbajar(propio, n - 1);\nSino\nEscribir 1;\nFinSi\nFinSubProceso\nAlgoritmo P\nDefinir c Como C <- Nuevo C();\nbajar(c, 40);\nFinAlgoritmo\n";
const RETARGETED: &str = "Clase C\nPublico Definir valor Como Entero;\nFinClase\nSubProceso cambiar(a Como C Por Referencia, v Como Entero Por Referencia)\na <- Nuevo C();\nv <- 5;\nFinSubProceso\nAlgoritmo P\nDimension celdas[2] Como C;\nceldas[1] <- Nuevo C();\ncambiar(celdas[1], celdas[1].valor);\nEscribir 1;\nFinAlgoritmo\n";

fn finished_session(program: &str) -> Result<(ApiSession, Value, u64), String> {
    let mut session = ApiSession::default();
    let resource = |outcome: Value| {
        outcome
            .pointer("/value/resource")
            .cloned()
            .ok_or_else(|| outcome.to_string())
    };
    let analysis = resource(session.call("create_analysis", &json!({"program":program})))?;
    let execution = resource(session.call("start", &json!({"analysis":analysis})))?;
    let advanced = session.call("advance", &json!({"resource":execution,"batch_size":4096}));
    let events = advanced
        .pointer("/value/events")
        .and_then(Value::as_array)
        .and_then(|events| u64::try_from(events.len()).ok())
        .ok_or_else(|| advanced.to_string())?;
    Ok((session, execution, events))
}

fn query(session: &mut ApiSession, operation: &str, execution: &Value, extra: &Value) -> Value {
    let mut arguments = extra.clone();
    if let Some(fields) = arguments.as_object_mut() {
        fields.insert("resource".to_owned(), execution.clone());
    }
    session.call(operation, &arguments)
}

fn assert_queries_follow_the_view(program: &str, step: usize) -> Result<usize, String> {
    let (mut session, execution, events) = finished_session(program)?;
    let mut resolved = 0_usize;
    for event in (0..events).step_by(step) {
        let view = query(
            &mut session,
            "query_state",
            &execution,
            &json!({"event":event}),
        );
        let objects = view
            .pointer("/value/objetos")
            .and_then(Value::as_object)
            .ok_or_else(|| view.to_string())?;
        for (identity, expected) in objects {
            let reference: u64 = identity.parse().map_err(|_| identity.clone())?;
            let arguments = json!({"event":event,"reference":reference});
            let found = query(&mut session, "query_object", &execution, &arguments);
            assert_eq!(found.get("value"), Some(expected), "{found}");
            resolved = resolved.saturating_add(1);
        }
        let arguments = json!({"event":event,"reference":u64::MAX});
        let absent = query(&mut session, "query_object", &execution, &arguments);
        assert!(absent.get("value").is_none(), "{absent}");
    }
    Ok(resolved)
}

#[test]
fn objects_behind_nested_collections_resolve_by_identity() -> Result<(), String> {
    assert!(assert_queries_follow_the_view(NESTED, 1)? > 0);
    Ok(())
}

#[test]
fn objects_held_by_every_frame_of_a_recursion_resolve_by_identity() -> Result<(), String> {
    assert!(assert_queries_follow_the_view(DEEP, 40)? > 40);
    Ok(())
}

#[test]
fn owners_of_retargeted_reference_parameters_resolve_by_identity() -> Result<(), String> {
    assert!(assert_queries_follow_the_view(RETARGETED, 1)? > 0);
    Ok(())
}

#[test]
fn a_program_without_objects_resolves_no_identity() -> Result<(), String> {
    let program = "Algoritmo P\nEscribir 1;\nFinAlgoritmo\n";
    assert_eq!(assert_queries_follow_the_view(program, 1)?, 0);
    Ok(())
}
