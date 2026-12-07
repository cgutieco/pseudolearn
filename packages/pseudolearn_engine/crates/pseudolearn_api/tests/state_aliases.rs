use pseudolearn_api::{ApiSession, ExecuteRequest, execute_program};
use serde_json::{Value, json};

fn request(program: &str, state_at: Option<usize>) -> ExecuteRequest {
    ExecuteRequest {
        program: program.to_owned(),
        observe: "events".to_owned(),
        state_at,
        ..ExecuteRequest::default()
    }
}

fn entered(program: &str, line: u64) -> Result<usize, String> {
    execute_program(&request(program, None))
        .events
        .iter()
        .position(|event| {
            event.get("class") == Some(&json!("statement_entered"))
                && event.get("line") == Some(&json!(line))
        })
        .ok_or_else(|| format!("missing statement at line {line}"))
}

fn state_entering(program: &str, line: u64) -> Result<Value, String> {
    execute_program(&request(program, Some(entered(program, line)?)))
        .state_at
        .ok_or_else(|| "missing state".to_owned())
}

const ELEMENT: &str = "SubProceso fijar(v Como Entero Por Referencia)\nv <- 9;\nFinSubProceso\nAlgoritmo P\nDimension a[2, 3] Como Entero;\na[1, 2] <- 4;\nfijar(a[1, 2]);\nFinAlgoritmo\n";
const FIELD: &str = "Clase C\nPublico Definir otro Como Entero;\nPublico Definir nombre Como Cadena;\nFinClase\nSubProceso fijar(v Como Cadena Por Referencia)\nv <- \"b\";\nFinSubProceso\nAlgoritmo P\nDefinir c Como C <- Nuevo C();\nc.nombre <- \"a\";\nfijar(c.nombre);\nFinAlgoritmo\n";
const SAME_NAME: &str = "SubProceso inc(x Como Entero Por Referencia)\nx <- x + 1;\nFinSubProceso\nAlgoritmo P\nDefinir x Como Entero <- 1;\ninc(x);\nFinAlgoritmo\n";
const FORWARDED: &str = "SubProceso dentro(v Como Entero Por Referencia)\nv <- 9;\nFinSubProceso\nSubProceso fuera(v Como Entero Por Referencia)\ndentro(v);\nFinSubProceso\nAlgoritmo P\nDefinir x Como Entero <- 1;\nfuera(x);\nFinAlgoritmo\n";
const FORWARDED_ELEMENT: &str = "SubProceso dentro(v Como Entero Por Referencia)\nv <- 9;\nFinSubProceso\nSubProceso fuera(w Como Entero Por Referencia)\ndentro(w);\nFinSubProceso\nAlgoritmo P\nDimension a[1] Como Entero;\na[0] <- 1;\nfuera(a[0]);\nFinAlgoritmo\n";

#[test]
fn a_parameter_bound_to_an_element_publishes_its_row_major_position() -> Result<(), String> {
    let view = state_entering(ELEMENT, 2)?;
    assert_eq!(
        view.pointer("/marcos/1/variables/v"),
        Some(&json!({"alias":{"ref":1,"indice":5}}))
    );
    assert_eq!(
        view.pointer("/objetos/1/arreglo/celdas/5"),
        Some(&json!({"valor":"4"}))
    );
    Ok(())
}

#[test]
fn a_parameter_bound_to_a_field_publishes_the_owner_and_the_field() -> Result<(), String> {
    assert_eq!(
        state_entering(FIELD, 6)?.pointer("/marcos/1/variables/v"),
        Some(&json!({"alias":{"ref":1,"campo":"nombre"}}))
    );
    Ok(())
}

#[test]
fn a_parameter_named_like_its_argument_is_still_an_alias() -> Result<(), String> {
    let view = state_entering(SAME_NAME, 2)?;
    assert_eq!(
        view.pointer("/marcos/1/variables/x"),
        Some(&json!({"alias":{"marco":0,"variable":"x"}}))
    );
    assert_eq!(
        view.pointer("/marcos/0/variables/x"),
        Some(&json!({"valor":"1"}))
    );
    Ok(())
}

#[test]
fn a_forwarded_reference_publishes_the_original_destination() -> Result<(), String> {
    let variable = state_entering(FORWARDED, 2)?;
    for frame in [1, 2] {
        assert_eq!(
            variable.pointer(&format!("/marcos/{frame}/variables/v")),
            Some(&json!({"alias":{"marco":0,"variable":"x"}}))
        );
    }
    let element = state_entering(FORWARDED_ELEMENT, 2)?;
    for path in ["/marcos/1/variables/w", "/marcos/2/variables/v"] {
        assert_eq!(
            element.pointer(path),
            Some(&json!({"alias":{"ref":1,"indice":0}}))
        );
    }
    Ok(())
}

#[test]
fn a_frame_query_adds_the_current_value_to_the_alias() -> Result<(), String> {
    let mut session = ApiSession::default();
    let analysis = session.call("create_analysis", &json!({"program":FIELD}));
    let execution = session.call(
        "start",
        &json!({"analysis":analysis.pointer("/value/resource")}),
    );
    let resource = execution
        .pointer("/value/resource")
        .ok_or("missing execution")?;
    session.call("advance", &json!({"resource":resource,"batch_size":4096}));
    let frame = session.call(
        "query_frame",
        &json!({"resource":resource,"event":entered(FIELD, 6)?,"frame":1}),
    );
    assert_eq!(
        frame.pointer("/value/variables/v"),
        Some(&json!({"alias":{"ref":1,"campo":"nombre"},"valor":"a","tipo":"texto"})),
        "{frame}"
    );
    Ok(())
}
