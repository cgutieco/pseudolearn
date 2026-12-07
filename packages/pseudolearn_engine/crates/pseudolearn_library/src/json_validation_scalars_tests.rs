use crate::json_syntax_error::{JsonSyntaxCode, JsonSyntaxError};
use crate::json_validation_scalars::{scan_literal, scan_number};

fn invalid(consumed: usize) -> Result<usize, JsonSyntaxError> {
    Err(JsonSyntaxError::consumed(
        JsonSyntaxCode::InvalidSyntax,
        consumed,
    ))
}

#[test]
fn accepts_strict_numbers_and_stops_at_the_first_foreign_byte() {
    for (text, end) in [
        ("0", 1),
        ("-0", 2),
        ("12,", 2),
        ("1E5", 3),
        ("1e400", 5),
        ("-1.25e-3]", 8),
        ("9223372036854775808", 19),
    ] {
        assert_eq!(scan_number(text, 0), Ok(end), "{text:?}");
    }
}

#[test]
fn rejects_malformed_numbers_after_the_offending_byte() {
    assert_eq!(scan_number("01", 0), invalid(2));
    assert_eq!(scan_number("1.x", 0), invalid(3));
    assert_eq!(scan_number("-x", 0), invalid(2));
    assert_eq!(scan_number("1ex", 0), invalid(3));
}

#[test]
fn reports_unexpected_end_for_truncated_numbers() {
    for text in ["-", "1.", "1e", "1e+"] {
        assert_eq!(
            scan_number(text, 0).map_err(|error| error.code),
            Err(JsonSyntaxCode::UnexpectedEnd),
            "{text:?}"
        );
    }
}

#[test]
fn accepts_complete_literals() {
    assert_eq!(scan_literal("true", 0), Ok(4));
    assert_eq!(scan_literal("false]", 0), Ok(5));
    assert_eq!(scan_literal("[null", 1), Ok(5));
}

#[test]
fn rejects_truncated_or_mismatched_literals() {
    assert_eq!(scan_literal("trux", 0), invalid(4));
    assert_eq!(
        scan_literal("nul", 0).map_err(|error| error.code),
        Err(JsonSyntaxCode::UnexpectedEnd)
    );
    assert_eq!(scan_literal("x", 0), invalid(1));
}
