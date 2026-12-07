use crate::json_syntax_error::{JsonSyntaxCode, JsonSyntaxError};
use crate::json_validation_strings::scan_string;

fn decoded(text: &str) -> Result<String, JsonSyntaxError> {
    scan_string(text, 0).map(|(value, _)| value)
}

#[test]
fn decodes_every_simple_escape_and_returns_the_end() {
    assert_eq!(
        scan_string(r#""\"\\\/\b\f\n\r\t" tail"#, 0),
        Ok(("\"\\/\u{8}\u{c}\n\r\t".to_owned(), 18))
    );
    assert_eq!(decoded("\"\""), Ok(String::new()));
}

#[test]
fn decodes_unicode_escapes_and_surrogate_pairs() {
    assert_eq!(decoded(r#""\u00e9\u0041""#), Ok("éA".to_owned()));
    assert_eq!(decoded(r#""\uD83D\uDE00""#), Ok("😀".to_owned()));
    assert_eq!(decoded(r#""\uDBFF\uDFFF""#), Ok("\u{10FFFF}".to_owned()));
}

#[test]
fn keeps_multibyte_text_and_the_delete_character() {
    assert_eq!(decoded("\"ñandú\u{7f}\""), Ok("ñandú\u{7f}".to_owned()));
}

#[test]
fn rejects_lone_surrogates_in_both_directions() {
    let expected = |consumed| {
        Err(JsonSyntaxError::consumed(
            JsonSyntaxCode::InvalidEscape,
            consumed,
        ))
    };
    assert_eq!(decoded(r#""\uDC00""#), expected(7));
    assert_eq!(decoded(r#""\uD800""#), expected(8));
    assert_eq!(decoded(r#""\uD800\u0041""#), expected(13));
    assert_eq!(decoded(r#""\uD800\x""#), expected(9));
}

#[test]
fn rejects_invalid_hexadecimal_and_unknown_escapes() {
    assert_eq!(
        decoded(r#""\u12G4""#),
        Err(JsonSyntaxError::consumed(JsonSyntaxCode::InvalidEscape, 7))
    );
    assert_eq!(
        decoded(r#""\q""#),
        Err(JsonSyntaxError::consumed(JsonSyntaxCode::InvalidEscape, 3))
    );
}

#[test]
fn reports_unexpected_end_inside_strings_and_escapes() {
    for text in [
        "\"abc",
        "\"\\",
        "\"\\u12",
        "\"\\uD800",
        "\"\\uD800\\",
        "\"\\uD800\\u",
    ] {
        assert_eq!(
            decoded(text).map_err(|error| error.code),
            Err(JsonSyntaxCode::UnexpectedEnd),
            "{text:?}"
        );
    }
}

#[test]
fn rejects_every_control_byte() {
    for control in 0u8..0x20 {
        let text = format!("\"a{}b\"", char::from(control));
        assert_eq!(
            decoded(&text),
            Err(JsonSyntaxError::consumed(JsonSyntaxCode::InvalidSyntax, 3))
        );
    }
}
