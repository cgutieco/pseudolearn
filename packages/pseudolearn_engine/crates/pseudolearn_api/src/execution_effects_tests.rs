use super::ExecutionResource;
use crate::ExecuteRequest;

#[test]
fn capture_output_handles_empty_and_non_ascii_writes() {
    let empty_request = ExecuteRequest {
        program: "Algoritmo Vacio\nEscribir \"\" Sin Saltar;\nFinAlgoritmo\n".to_owned(),
        ..ExecuteRequest::default()
    };
    let empty = ExecutionResource::start(&empty_request);
    assert!(empty.is_ok());
    if let Ok(mut execution) = empty {
        assert!(execution.advance(64).is_ok());
        assert_eq!(execution.output_cursor, 0);
        assert!(execution.effects.tape().entries().is_empty());
    }

    let utf8_request = ExecuteRequest {
        program: "Algoritmo Utf8\nEscribir \"áéíóú ñ 🚀\";\nFinAlgoritmo\n".to_owned(),
        ..ExecuteRequest::default()
    };
    let utf8 = ExecutionResource::start(&utf8_request);
    assert!(utf8.is_ok());
    if let Ok(mut execution) = utf8 {
        let step = execution.advance(64);
        assert!(step.is_ok());
        assert_eq!(
            step.ok().and_then(|value| value
                .get("output")
                .and_then(|text_value| text_value.as_str())
                .map(str::to_owned)),
            Some("áéíóú ñ 🚀\n".to_owned())
        );
        assert_eq!(execution.effects.tape().entries().len(), 1);
    }
}
