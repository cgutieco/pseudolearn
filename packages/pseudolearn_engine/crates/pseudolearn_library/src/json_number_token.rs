#![forbid(unsafe_code)]

use pseudolearn_runtime::MemoryError;

pub fn token_as_integer(token: &str) -> Result<Option<i64>, MemoryError> {
    let parsed: serde_json::Value =
        serde_json::from_str(token).map_err(|_| MemoryError::Internal)?;
    Ok(parsed.as_number().and_then(serde_json::Number::as_i64))
}

pub fn token_as_real(token: &str) -> Result<Option<u64>, MemoryError> {
    let parsed: serde_json::Value =
        serde_json::from_str(token).map_err(|_| MemoryError::Internal)?;
    Ok(parsed
        .as_number()
        .and_then(serde_json::Number::as_f64)
        .filter(|value| value.is_finite())
        .map(f64::to_bits))
}
