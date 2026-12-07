use crate::json_syntax_error::{JsonSyntaxCode, JsonSyntaxError};
use crate::json_validation::validate;

fn code(text: &str, maximum_depth: usize) -> Option<JsonSyntaxCode> {
    validate(text, maximum_depth).err().map(|error| error.code)
}

#[test]
fn accepts_every_kind_with_surrounding_whitespace() {
    for text in [
        "null",
        " true ",
        "\tfalse\n",
        "-12.5e+3",
        "\"texto\"",
        "[ ]",
        "{ }",
        "\r\n[1, \"a\", {\"b\": [null]}]\n",
    ] {
        assert_eq!(validate(text, 64), Ok(()), "{text:?}");
    }
}

#[test]
fn reports_unexpected_end_for_empty_or_blank_text() {
    assert_eq!(
        validate("", 64),
        Err(JsonSyntaxError::consumed(JsonSyntaxCode::UnexpectedEnd, 0))
    );
    assert_eq!(
        validate("   ", 64),
        Err(JsonSyntaxError::consumed(JsonSyntaxCode::UnexpectedEnd, 3))
    );
    assert_eq!(code("{\"a\":", 64), Some(JsonSyntaxCode::UnexpectedEnd));
}

#[test]
fn accepts_the_limit_and_rejects_one_more_level_in_every_container_shape() {
    for depth in [1usize, 126, 127, 128, 129, 4096] {
        let arrays = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        let objects = format!("{}0{}", "{\"a\":".repeat(depth), "}".repeat(depth));
        let mixed = format!("{}0{}", "[{\"k\":".repeat(depth), "}]".repeat(depth));
        assert_eq!(validate(&arrays, depth), Ok(()));
        assert_eq!(validate(&objects, depth), Ok(()));
        assert_eq!(validate(&mixed, depth.saturating_mul(2)), Ok(()));
        let deeper = "[".repeat(depth.saturating_add(1));
        assert_eq!(
            validate(&deeper, depth),
            Err(JsonSyntaxError::consumed(
                JsonSyntaxCode::DepthExceeded,
                depth.saturating_add(1)
            ))
        );
        let deeper_objects = "{\"a\":".repeat(depth.saturating_add(1));
        assert_eq!(
            code(&deeper_objects, depth),
            Some(JsonSyntaxCode::DepthExceeded)
        );
        assert_eq!(
            code(&mixed, depth.saturating_mul(2).saturating_sub(1)),
            Some(JsonSyntaxCode::DepthExceeded)
        );
    }
}

#[test]
fn validates_far_beyond_the_host_stack_without_recursion() {
    let depth = 200_000;
    let arrays = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    assert_eq!(validate(&arrays, depth), Ok(()));
}

#[test]
fn detects_duplicate_keys_only_within_the_same_object() {
    let depth = 3000;
    let duplicated = format!(
        "{}{{\"x\":1,\"x\":2}}{}",
        "[".repeat(depth),
        "]".repeat(depth)
    );
    assert_eq!(code(&duplicated, 4096), Some(JsonSyntaxCode::DuplicateKey));
    assert_eq!(validate("[{\"x\":1},{\"x\":2}]", 64), Ok(()));
    assert_eq!(validate("{\"x\":{\"x\":1}}", 64), Ok(()));
}

#[test]
fn reports_trailing_content_after_a_deep_document() {
    let text = format!("{}{} x", "[".repeat(500), "]".repeat(500));
    assert_eq!(
        validate(&text, 500),
        Err(JsonSyntaxError::consumed(
            JsonSyntaxCode::TrailingContent,
            1002
        ))
    );
}

#[test]
fn rejects_separators_and_closers_out_of_place() {
    for text in [
        "[1,]",
        "{\"a\":1,}",
        "[1}",
        "{\"a\":1]",
        "{1:2}",
        "{\"a\" 1}",
        "[1 2]",
        ",",
    ] {
        assert_eq!(
            code(text, 64),
            Some(JsonSyntaxCode::InvalidSyntax),
            "{text:?}"
        );
    }
}

#[test]
fn names_every_code_on_the_wire() {
    let names = [
        JsonSyntaxCode::InvalidSyntax,
        JsonSyntaxCode::UnexpectedEnd,
        JsonSyntaxCode::DuplicateKey,
        JsonSyntaxCode::DepthExceeded,
        JsonSyntaxCode::InvalidEscape,
        JsonSyntaxCode::TrailingContent,
    ]
    .map(JsonSyntaxCode::wire_name);
    assert_eq!(
        names,
        [
            "invalidSyntax",
            "unexpectedEnd",
            "duplicateKey",
            "depthExceeded",
            "invalidEscape",
            "trailingContent"
        ]
    );
}
