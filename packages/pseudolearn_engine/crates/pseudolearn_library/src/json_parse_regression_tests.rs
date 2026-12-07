use crate::json_parse::parse_json;
use pseudolearn_runtime::JsonResultValue;

fn failure(text: &str, maximum_depth: usize) -> Option<(String, i64, i64)> {
    match parse_json(text, maximum_depth) {
        Ok(JsonResultValue::Error(error)) => Some((error.code, error.line, error.column)),
        _ => None,
    }
}

fn assert_failures(cases: &[(&str, usize, &str, i64, i64)]) {
    for (text, maximum_depth, code, line, column) in cases {
        assert_eq!(
            failure(text, *maximum_depth),
            Some(((*code).to_owned(), *line, *column)),
            "{text:?}"
        );
    }
}

#[test]
fn keeps_duplicate_key_positions_after_the_closing_quote_and_spaces() {
    assert_failures(&[
        (r#"{"a":1,"a":2}"#, 64, "duplicateKey", 1, 10),
        (r#"{"ab":1,  "ab" :2}"#, 64, "duplicateKey", 1, 15),
        (r#"{"\u0061":1, "a" :2}"#, 64, "duplicateKey", 1, 17),
        (r#"{"a":1,"a"}"#, 64, "duplicateKey", 1, 11),
    ]);
}

#[test]
fn keeps_escape_positions() {
    assert_failures(&[
        (r#""\uD800""#, 64, "invalidEscape", 1, 8),
        (r#""\uD800\u0041""#, 64, "invalidEscape", 1, 13),
        (r#""\uD800\uD800""#, 64, "invalidEscape", 1, 13),
        (r#""\uD800\x""#, 64, "invalidEscape", 1, 9),
        (r#""\uD800\""#, 64, "invalidEscape", 1, 9),
        (r#""\uD800\u""#, 64, "unexpectedEnd", 1, 11),
        (r#""\uDC00""#, 64, "invalidEscape", 1, 7),
        (r#""\u12G4""#, 64, "invalidEscape", 1, 7),
        (r#""\u12""#, 64, "unexpectedEnd", 1, 7),
        (r#""\q""#, 64, "invalidEscape", 1, 3),
        ("\"a\nb\"", 64, "invalidSyntax", 2, 1),
        ("\"a\tb\"", 64, "invalidSyntax", 1, 3),
    ]);
}

#[test]
fn keeps_number_and_literal_positions() {
    assert_failures(&[
        ("[01]", 64, "invalidSyntax", 1, 3),
        ("01", 64, "invalidSyntax", 1, 2),
        ("1.x", 64, "invalidSyntax", 1, 3),
        ("-x", 64, "invalidSyntax", 1, 2),
        ("1ex", 64, "invalidSyntax", 1, 3),
        ("1.", 64, "unexpectedEnd", 1, 3),
        ("-", 64, "unexpectedEnd", 1, 2),
        ("1e", 64, "unexpectedEnd", 1, 3),
        ("1e+", 64, "unexpectedEnd", 1, 4),
        ("trux", 64, "invalidSyntax", 1, 4),
        ("tru", 64, "unexpectedEnd", 1, 4),
        ("NaN", 64, "invalidSyntax", 1, 1),
    ]);
}

#[test]
fn keeps_structural_positions() {
    assert_failures(&[
        ("[1,]", 64, "invalidSyntax", 1, 4),
        (r#"{"a" 1}"#, 64, "invalidSyntax", 1, 6),
        (r#"{"a":}"#, 64, "invalidSyntax", 1, 6),
        ("{,}", 64, "invalidSyntax", 1, 2),
        (r#"{"a":1,}"#, 64, "invalidSyntax", 1, 8),
        ("[1 2]", 64, "invalidSyntax", 1, 4),
        ("]", 64, "invalidSyntax", 1, 1),
        ("  x", 64, "invalidSyntax", 1, 3),
        (r#"{"a":1 "b":2}"#, 64, "invalidSyntax", 1, 8),
        ("{1:2}", 64, "invalidSyntax", 1, 2),
        ("true false", 64, "trailingContent", 1, 6),
        ("[[0]]x", 64, "trailingContent", 1, 6),
        ("[[[]]", 64, "unexpectedEnd", 1, 6),
    ]);
}

#[test]
fn keeps_depth_positions_after_the_opening_bracket() {
    assert_failures(&[
        ("[[[1]]]", 2, "depthExceeded", 1, 3),
        ("[ [ [1] ] ]", 2, "depthExceeded", 1, 5),
        (r#"{"a":{"b":{"c":1}}}"#, 2, "depthExceeded", 1, 11),
        ("[[[x y [[[", 2, "depthExceeded", 1, 3),
        ("[[]]", 1, "depthExceeded", 1, 3),
        ("[{}]", 1, "depthExceeded", 1, 3),
        ("[[ , 1]]", 1, "depthExceeded", 1, 5),
    ]);
}
