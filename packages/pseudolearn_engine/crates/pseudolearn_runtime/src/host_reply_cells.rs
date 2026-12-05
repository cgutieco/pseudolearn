use crate::{HostReply, HostValue, JsonResultValue, MemoryError, text_cells};

pub fn reply_cells_bound(reply: &HostReply) -> Result<Option<u64>, MemoryError> {
    match reply {
        HostReply::Committed(value) => committed_cells_bound(value),
        HostReply::Failed(error) | HostReply::Uncertain(error) => text_bound(&error.code).map(Some),
    }
}

fn committed_cells_bound(value: &HostValue) -> Result<Option<u64>, MemoryError> {
    match value {
        HostValue::Integer(_)
        | HostValue::HttpMethod(_)
        | HostValue::JsonKind(_)
        | HostValue::Real(_)
        | HostValue::Boolean(_)
        | HostValue::OptionalBoolean(_)
        | HostValue::OptionalInteger(_)
        | HostValue::OptionalReal(_)
        | HostValue::OptionalText(None)
        | HostValue::OptionalJsonValue(None)
        | HostValue::OptionalDateTime(None)
        | HostValue::JsonResult(JsonResultValue::Error(_)) => Ok(Some(0)),
        HostValue::Text(text) | HostValue::OptionalText(Some(text)) => text_bound(text).map(Some),
        _ => Ok(None),
    }
}

fn text_bound(text: &str) -> Result<u64, MemoryError> {
    text_cells(u64::try_from(text.chars().count()).map_err(|_| MemoryError::Resource)?)
}
