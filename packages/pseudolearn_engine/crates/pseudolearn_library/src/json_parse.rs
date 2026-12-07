#![forbid(unsafe_code)]

use crate::json_syntax_error::{JsonSyntaxCode, JsonSyntaxError};
use pseudolearn_runtime::{JsonFailure, JsonResultValue, MAXIMUM_JSON_DEPTH, MemoryError};

pub fn parse_json(text: &str, maximum_depth: usize) -> Result<JsonResultValue, MemoryError> {
    if text.starts_with('\u{feff}') {
        return Ok(JsonResultValue::Error(JsonFailure {
            code: JsonSyntaxCode::InvalidSyntax.wire_name().to_owned(),
            line: 1,
            column: 1,
        }));
    }
    let effective_depth = maximum_depth.min(MAXIMUM_JSON_DEPTH);
    if let Err(error) = crate::json_validation::validate(text, effective_depth) {
        return failure(text, error).map(JsonResultValue::Error);
    }
    crate::json_text::compact_source(text).map(JsonResultValue::Value)
}

fn failure(text: &str, error: JsonSyntaxError) -> Result<JsonFailure, MemoryError> {
    let (line, column) = if error.code == JsonSyntaxCode::UnexpectedEnd {
        crate::json_positions::end_of_text(text)
    } else {
        crate::json_positions::consumed_position(text, error.consumed)
    };
    Ok(JsonFailure {
        code: error.code.wire_name().to_owned(),
        line: i64::try_from(line).map_err(|_| MemoryError::Resource)?,
        column: i64::try_from(column).map_err(|_| MemoryError::Resource)?,
    })
}
