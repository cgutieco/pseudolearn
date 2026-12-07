#![forbid(unsafe_code)]

use crate::json_syntax_error::{JsonSyntaxCode, JsonSyntaxError};

pub(crate) fn scan_number(text: &str, start: usize) -> Result<usize, JsonSyntaxError> {
    let bytes = text.as_bytes();
    let mut cursor = start;
    if bytes.get(cursor) == Some(&b'-') {
        cursor = cursor.saturating_add(1);
    }
    let first = *bytes
        .get(cursor)
        .ok_or_else(|| JsonSyntaxError::unexpected_end(text))?;
    match first {
        b'0' => {
            cursor = cursor.saturating_add(1);
            if bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                return Err(invalid(cursor));
            }
        }
        b'1'..=b'9' => cursor = skip_digits(bytes, cursor),
        _ => return Err(invalid(cursor)),
    }
    scan_fraction_and_exponent(text, cursor)
}

pub(crate) fn scan_literal(text: &str, start: usize) -> Result<usize, JsonSyntaxError> {
    let bytes = text.as_bytes();
    let expected: &[u8] = match bytes.get(start) {
        Some(b't') => b"true",
        Some(b'f') => b"false",
        Some(b'n') => b"null",
        _ => return Err(invalid(start)),
    };
    let mut cursor = start;
    for wanted in expected {
        let found = *bytes
            .get(cursor)
            .ok_or_else(|| JsonSyntaxError::unexpected_end(text))?;
        if found != *wanted {
            return Err(invalid(cursor));
        }
        cursor = cursor.saturating_add(1);
    }
    Ok(cursor)
}

fn scan_fraction_and_exponent(text: &str, start: usize) -> Result<usize, JsonSyntaxError> {
    let bytes = text.as_bytes();
    let mut cursor = start;
    if bytes.get(cursor) == Some(&b'.') {
        cursor = cursor.saturating_add(1);
        let digits_end = skip_digits(bytes, cursor);
        if digits_end == cursor {
            return match bytes.get(cursor) {
                Some(_) => Err(invalid(cursor)),
                None => Err(JsonSyntaxError::unexpected_end(text)),
            };
        }
        cursor = digits_end;
    }
    if matches!(bytes.get(cursor), Some(b'e' | b'E')) {
        return scan_exponent(text, cursor.saturating_add(1));
    }
    Ok(cursor)
}

fn scan_exponent(text: &str, start: usize) -> Result<usize, JsonSyntaxError> {
    let bytes = text.as_bytes();
    let mut cursor = start;
    if matches!(bytes.get(cursor), Some(b'+' | b'-')) {
        cursor = cursor.saturating_add(1);
    }
    let first = *bytes
        .get(cursor)
        .ok_or_else(|| JsonSyntaxError::unexpected_end(text))?;
    if !first.is_ascii_digit() {
        return Err(invalid(cursor));
    }
    Ok(skip_digits(bytes, cursor))
}

fn skip_digits(bytes: &[u8], start: usize) -> usize {
    let mut cursor = start;
    while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
        cursor = cursor.saturating_add(1);
    }
    cursor
}

fn invalid(index: usize) -> JsonSyntaxError {
    JsonSyntaxError::after_byte(JsonSyntaxCode::InvalidSyntax, index)
}
