use crate::json_parse::parse_json;
use pseudolearn_runtime::JsonResultValue;

fn error_code(text: &str, maximum_depth: usize) -> Option<String> {
    match parse_json(text, maximum_depth) {
        Ok(JsonResultValue::Error(error)) => Some(error.code),
        _ => None,
    }
}

#[test]
fn accepts_all_json_kinds_and_valid_surrogate_pairs() {
    assert!(matches!(
        parse_json(
            r#"{"n":null,"b":true,"i":1,"r":1.5,"s":"x","a":[],"o":{}}"#,
            64
        ),
        Ok(JsonResultValue::Value(_))
    ));
    assert!(matches!(
        parse_json(r#""\uD83D\uDE00""#, 64),
        Ok(JsonResultValue::Value(_))
    ));
}

#[test]
fn reports_duplicate_keys_invalid_escapes_and_trailing_content() {
    assert_eq!(
        error_code(r#"{"a":1,"a":2}"#, 64),
        Some("duplicateKey".to_owned())
    );
    assert_eq!(
        error_code(r#""\uD800""#, 64),
        Some("invalidEscape".to_owned())
    );
    assert_eq!(
        error_code("true false", 64),
        Some("trailingContent".to_owned())
    );
}

#[test]
fn enforces_inclusive_container_depth_and_rejects_bom() {
    let accepted = format!("{}0{}", "[".repeat(64), "]".repeat(64));
    let rejected = format!("{}0{}", "[".repeat(65), "]".repeat(65));
    assert!(matches!(
        parse_json(&accepted, 64),
        Ok(JsonResultValue::Value(_))
    ));
    assert_eq!(error_code(&rejected, 64), Some("depthExceeded".to_owned()));
    assert_eq!(
        error_code("\u{feff}1", 64),
        Some("invalidSyntax".to_owned())
    );
}

#[test]
fn records_error_positions_and_unexpected_end() {
    let result = parse_json("[\n  1,\n    x\n]", 64);
    assert!(matches!(&result, Ok(JsonResultValue::Error(_))));
    if let Ok(JsonResultValue::Error(error)) = result {
        assert_eq!((error.line, error.column), (3, 5));
    }
    assert_eq!(error_code("[1", 64), Some("unexpectedEnd".to_owned()));
}

#[test]
fn reports_empty_text_at_line_one_column_one() {
    let result = parse_json("", 64);
    assert!(matches!(&result, Ok(JsonResultValue::Error(_))));
    if let Ok(JsonResultValue::Error(error)) = result {
        assert_eq!(error.code, "unexpectedEnd");
        assert_eq!((error.line, error.column), (1, 1));
    }
}

fn nested_arrays(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

fn failure(text: &str, maximum_depth: usize) -> Option<(String, i64, i64)> {
    match parse_json(text, maximum_depth) {
        Ok(JsonResultValue::Error(error)) => Some((error.code, error.line, error.column)),
        _ => None,
    }
}

#[test]
fn accepts_documents_at_the_limit_beyond_one_hundred_twenty_seven_levels() {
    for depth in [1, 126, 127, 128, 129, 4096] {
        assert!(matches!(
            parse_json(&nested_arrays(depth), depth),
            Ok(JsonResultValue::Value(_))
        ));
        let column = i64::try_from(depth).unwrap_or(i64::MAX).saturating_add(1);
        assert_eq!(
            failure(&"[".repeat(depth.saturating_add(1)), depth),
            Some(("depthExceeded".to_owned(), 1, column))
        );
        assert_eq!(
            failure(&nested_arrays(depth.saturating_add(1)), depth),
            Some(("depthExceeded".to_owned(), 1, column.saturating_add(1)))
        );
    }
}

#[test]
fn clamps_the_configured_depth_to_the_effective_maximum() {
    assert!(matches!(
        parse_json(&nested_arrays(4096), 5000),
        Ok(JsonResultValue::Value(_))
    ));
    assert_eq!(
        failure(&nested_arrays(4097), 5000),
        Some(("depthExceeded".to_owned(), 1, 4098))
    );
    assert_eq!(
        failure(&"[".repeat(1_000_000), usize::MAX),
        Some(("depthExceeded".to_owned(), 1, 4097))
    );
}

#[test]
fn reports_syntax_errors_found_before_the_depth_is_exceeded() {
    let text = format!("{}x", "[".repeat(200));
    assert_eq!(
        failure(&text, 1000),
        Some(("invalidSyntax".to_owned(), 1, 201))
    );
    assert_eq!(
        failure(&format!("{}x", "[".repeat(100)), 128),
        Some(("invalidSyntax".to_owned(), 1, 101))
    );
}

#[test]
fn counts_decimal_numbers_as_scalars_at_the_deepest_level() {
    assert!(matches!(
        parse_json("[1.5,1e400,-0]", 1),
        Ok(JsonResultValue::Value(_))
    ));
    assert!(matches!(
        parse_json(r#"{"a":-1.5}"#, 1),
        Ok(JsonResultValue::Value(_))
    ));
}
