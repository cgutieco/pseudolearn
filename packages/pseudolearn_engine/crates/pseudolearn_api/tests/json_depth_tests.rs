use pseudolearn_api::{ExecuteRequest, ExecuteResponse, ExecutionLimits, execute_program};
use serde_json::json;

fn nested_parse_program(levels: usize) -> String {
    format!(
        "algorithm P\ndefine text as string <- \"\";\ndefine level as integer;\nfor level <- 1 to {levels} do\ntext <- concat(\"[\", concat(text, \"]\"));\nendFor\nswitch parseJson(text) do\nsuccess(document): write document.kind();\nfailure(problem): write problem.code, \" \", problem.jsonLine, \":\", problem.jsonColumn;\nendSwitch\nendAlgorithm\n"
    )
}

fn run(program: &str, max_json_depth: Option<usize>) -> ExecuteResponse {
    execute_program(&ExecuteRequest {
        program: program.to_owned(),
        profile: "en".to_owned(),
        limits: ExecutionLimits {
            max_json_depth,
            ..Default::default()
        },
        ..Default::default()
    })
}

fn completed_output(program: &str, max_json_depth: Option<usize>) -> String {
    let response = run(program, max_json_depth);
    assert_eq!(
        response.termination.get("kind"),
        Some(&json!("completed")),
        "{response:?}"
    );
    response.output
}

#[test]
fn accepts_documents_at_a_limit_above_one_hundred_twenty_seven() {
    for limit in [127, 128, 129] {
        assert_eq!(
            completed_output(&nested_parse_program(limit), Some(limit)),
            "Array\n"
        );
        assert_eq!(
            completed_output(&nested_parse_program(limit + 1), Some(limit)),
            format!("DepthExceeded 1:{}\n", limit + 2)
        );
    }
}

#[test]
fn clamps_an_unbounded_limit_to_the_effective_maximum() {
    assert_eq!(
        completed_output(&nested_parse_program(4096), Some(usize::MAX)),
        "Array\n"
    );
    assert_eq!(
        completed_output(&nested_parse_program(4097), Some(usize::MAX)),
        "DepthExceeded 1:4098\n"
    );
}

#[test]
fn queries_built_values_deeper_than_the_parse_limit() {
    let program = "algorithm P\ndefine value as JsonValue <- jsonArray();\ndefine level as integer;\nfor level <- 2 to 200 do\nvalue <- jsonArray().withElement(value);\nendFor\nwrite value.kind(), \" \", value.length(), \" \", length(jsonText(value));\nswitch value.element(0) do\nsome(inner): write inner.kind(), \" \", inner.length();\nnone: write \"none\";\nendSwitch\nswitch parseJson(jsonText(value)) do\nsuccess(document): write document.kind();\nfailure(problem): write problem.code;\nendSwitch\nendAlgorithm\n";
    assert_eq!(
        completed_output(program, None),
        "Array 1 400\nArray 1\nDepthExceeded\n"
    );
}

#[test]
fn queries_and_extends_deep_built_objects() {
    let program = "algorithm P\ndefine value as JsonValue <- jsonInteger(7);\ndefine level as integer;\nfor level <- 1 to 200 do\nvalue <- jsonObject().withField(\"a\", value);\nendFor\ndefine keys as vector<string> <- value.keys();\nwrite value.kind(), \" \", value.length(), \" \", keys[0];\nswitch value.field(\"a\") do\nsome(inner): write inner.kind(), \" \", inner.keys()[0];\nnone: write \"none\";\nendSwitch\nwrite value.withField(\"b\", jsonBoolean(true)).length();\nendAlgorithm\n";
    assert_eq!(completed_output(program, None), "Object 1 a\nObject a\n2\n");
}

#[test]
fn still_rejects_a_zero_depth_limit_as_usage() {
    let response = run(&nested_parse_program(1), Some(0));
    assert_eq!(
        response.termination.get("code"),
        Some(&json!("usage")),
        "{response:?}"
    );
}
