#![forbid(unsafe_code)]

use crate::json_syntax_error::{JsonSyntaxCode, JsonSyntaxError};

const LEADING_SURROGATES: std::ops::RangeInclusive<u32> = 0xD800..=0xDBFF;
const TRAILING_SURROGATES: std::ops::RangeInclusive<u32> = 0xDC00..=0xDFFF;

pub(crate) fn scan_string(text: &str, start: usize) -> Result<(String, usize), JsonSyntaxError> {
    let bytes = text.as_bytes();
    let mut decoded = String::new();
    let mut cursor = start.saturating_add(1);
    let mut segment_start = cursor;
    loop {
        let byte = *bytes
            .get(cursor)
            .ok_or_else(|| JsonSyntaxError::unexpected_end(text))?;
        match byte {
            b'"' => {
                decoded.push_str(segment(text, segment_start, cursor)?);
                return Ok((decoded, cursor.saturating_add(1)));
            }
            b'\\' => {
                decoded.push_str(segment(text, segment_start, cursor)?);
                cursor = scan_escape(text, cursor.saturating_add(1), &mut decoded)?;
                segment_start = cursor;
            }
            0x00..=0x1F => return Err(syntax(JsonSyntaxCode::InvalidSyntax, cursor)),
            _ => cursor = cursor.saturating_add(1),
        }
    }
}

fn scan_escape(text: &str, index: usize, decoded: &mut String) -> Result<usize, JsonSyntaxError> {
    let byte = *text
        .as_bytes()
        .get(index)
        .ok_or_else(|| JsonSyntaxError::unexpected_end(text))?;
    let simple = match byte {
        b'"' => '"',
        b'\\' => '\\',
        b'/' => '/',
        b'b' => '\u{8}',
        b'f' => '\u{c}',
        b'n' => '\n',
        b'r' => '\r',
        b't' => '\t',
        b'u' => return scan_unicode(text, index, decoded),
        _ => return Err(syntax(JsonSyntaxCode::InvalidEscape, index)),
    };
    decoded.push(simple);
    Ok(index.saturating_add(1))
}

fn scan_unicode(text: &str, marker: usize, decoded: &mut String) -> Result<usize, JsonSyntaxError> {
    let (first, cursor) = hex_unit(text, marker)?;
    if TRAILING_SURROGATES.contains(&first) {
        return Err(escape_at(cursor));
    }
    if !LEADING_SURROGATES.contains(&first) {
        decoded.push(char::from_u32(first).ok_or_else(|| escape_at(cursor))?);
        return Ok(cursor);
    }
    expect_byte(text, cursor, b'\\')?;
    let second_marker = cursor.saturating_add(1);
    expect_byte(text, second_marker, b'u')?;
    let (second, end) = hex_unit(text, second_marker)?;
    if !TRAILING_SURROGATES.contains(&second) {
        return Err(escape_at(end));
    }
    let scalar = 0x10000_u32
        .saturating_add((first.saturating_sub(0xD800)) << 10)
        .saturating_add(second.saturating_sub(0xDC00));
    decoded.push(char::from_u32(scalar).ok_or_else(|| escape_at(end))?);
    Ok(end)
}

fn expect_byte(text: &str, index: usize, wanted: u8) -> Result<(), JsonSyntaxError> {
    match text.as_bytes().get(index) {
        Some(found) if *found == wanted => Ok(()),
        Some(_) => Err(syntax(JsonSyntaxCode::InvalidEscape, index)),
        None => Err(JsonSyntaxError::unexpected_end(text)),
    }
}

fn hex_unit(text: &str, marker: usize) -> Result<(u32, usize), JsonSyntaxError> {
    let start = marker.saturating_add(1);
    let end = start.saturating_add(4);
    let digits = text
        .as_bytes()
        .get(start..end)
        .ok_or_else(|| JsonSyntaxError::unexpected_end(text))?;
    let value = digits.iter().try_fold(0_u32, |total, digit| {
        char::from(*digit)
            .to_digit(16)
            .map(|nibble| (total << 4) | nibble)
    });
    value
        .map(|value| (value, end))
        .ok_or_else(|| escape_at(end))
}

fn segment(text: &str, start: usize, end: usize) -> Result<&str, JsonSyntaxError> {
    text.get(start..end)
        .ok_or_else(|| syntax(JsonSyntaxCode::InvalidSyntax, start))
}

fn escape_at(consumed: usize) -> JsonSyntaxError {
    JsonSyntaxError::consumed(JsonSyntaxCode::InvalidEscape, consumed)
}

fn syntax(code: JsonSyntaxCode, index: usize) -> JsonSyntaxError {
    JsonSyntaxError::after_byte(code, index)
}
