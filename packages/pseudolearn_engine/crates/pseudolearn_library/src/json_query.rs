#![forbid(unsafe_code)]

use crate::json_number_token::{token_as_integer, token_as_real};
use crate::json_source_scan::{scan_array_elements, scan_object_fields};
use crate::json_text::{normalize_text, parse_scalar};
use pseudolearn_runtime::{HostValue, JsonNodeKind, MemoryError};

pub fn kind(text: &str) -> Result<HostValue, MemoryError> {
    let ordinal = match normalize_text(text)?.as_bytes().first() {
        Some(b'n') => JsonNodeKind::Null,
        Some(b't' | b'f') => JsonNodeKind::Boolean,
        Some(b'-' | b'0'..=b'9') => JsonNodeKind::Number,
        Some(b'"') => JsonNodeKind::String,
        Some(b'[') => JsonNodeKind::Array,
        Some(b'{') => JsonNodeKind::Object,
        _ => return Err(MemoryError::Internal),
    };
    Ok(HostValue::JsonKind(ordinal.tag()))
}

pub fn as_boolean(text: &str) -> Result<HostValue, MemoryError> {
    let value = match normalize_text(text)?.as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    };
    Ok(HostValue::OptionalBoolean(value))
}

pub fn as_integer(text: &str) -> Result<HostValue, MemoryError> {
    let source = normalize_text(text)?;
    if !matches!(source.as_bytes().first(), Some(b'-' | b'0'..=b'9')) {
        let _ = scalar(&source)?;
        return Ok(HostValue::OptionalInteger(None));
    }
    Ok(HostValue::OptionalInteger(token_as_integer(&source)?))
}

pub fn as_real(text: &str) -> Result<HostValue, MemoryError> {
    let source = normalize_text(text)?;
    if !matches!(source.as_bytes().first(), Some(b'-' | b'0'..=b'9')) {
        let _ = scalar(&source)?;
        return Ok(HostValue::OptionalReal(None));
    }
    Ok(HostValue::OptionalReal(token_as_real(&source)?))
}

pub fn as_text(text: &str) -> Result<HostValue, MemoryError> {
    let value = scalar(text)?;
    Ok(HostValue::OptionalText(
        value
            .as_ref()
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
    ))
}

pub fn length(text: &str) -> Result<HostValue, MemoryError> {
    let source = normalize_text(text)?;
    let count = match source.as_bytes().first() {
        Some(b'[') => scan_array_elements(&source)?.len(),
        Some(b'{') => scan_object_fields(&source)?.len(),
        _ => 0,
    };
    i64::try_from(count)
        .map(HostValue::Integer)
        .map_err(|_| MemoryError::Resource)
}

pub fn element(text: &str, index: i64) -> Result<HostValue, MemoryError> {
    let source = normalize_text(text)?;
    let Some(index) = usize::try_from(index).ok() else {
        return Ok(HostValue::OptionalJsonValue(None));
    };
    if source.as_bytes().first() != Some(&b'[') {
        return Ok(HostValue::OptionalJsonValue(None));
    }
    let found = scan_array_elements(&source)?
        .get(index)
        .map(|span| slice(&source, span.start, span.end))
        .transpose()?;
    Ok(HostValue::OptionalJsonValue(found))
}

pub fn field(text: &str, name: &str) -> Result<HostValue, MemoryError> {
    let source = normalize_text(text)?;
    if source.as_bytes().first() != Some(&b'{') {
        return Ok(HostValue::OptionalJsonValue(None));
    }
    let found = scan_object_fields(&source)?
        .iter()
        .find(|span| span.name == name)
        .map(|span| slice(&source, span.value_start, span.value_end))
        .transpose()?;
    Ok(HostValue::OptionalJsonValue(found))
}

pub fn keys(text: &str) -> Result<HostValue, MemoryError> {
    let source = normalize_text(text)?;
    if source.as_bytes().first() != Some(&b'{') {
        return Ok(HostValue::TextList(Vec::new()));
    }
    let names = scan_object_fields(&source)?
        .into_iter()
        .map(|span| span.name)
        .collect();
    Ok(HostValue::TextList(names))
}

fn scalar(text: &str) -> Result<Option<serde_json::Value>, MemoryError> {
    let source = normalize_text(text)?;
    if matches!(source.as_bytes().first(), Some(b'[' | b'{')) {
        return Ok(None);
    }
    parse_scalar(&source).map(Some)
}

fn slice(source: &str, start: usize, end: usize) -> Result<String, MemoryError> {
    source
        .get(start..end)
        .map(str::to_owned)
        .ok_or(MemoryError::Internal)
}
