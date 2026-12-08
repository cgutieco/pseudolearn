use crate::{Heap, HostReply, HostValue, JsonResultValue, MemoryError};
use pseudolearn_abi::{EffectOperation, EffectValueKind, Handle};

pub fn decode_host_value(
    heap: &Heap,
    kind: EffectValueKind,
    word: u64,
) -> Result<HostValue, MemoryError> {
    match kind {
        EffectValueKind::Integer => Ok(HostValue::Integer(i64::from_ne_bytes(word.to_ne_bytes()))),
        EffectValueKind::Real => Ok(HostValue::Real(word)),
        EffectValueKind::Boolean => Ok(HostValue::Boolean(word != 0)),
        EffectValueKind::HttpMethod => Ok(HostValue::HttpMethod(
            crate::HttpMethod::from_tag(word).ok_or(MemoryError::Internal)?,
        )),
        EffectValueKind::JsonKind => Ok(HostValue::JsonKind(
            u8::try_from(word).map_err(|_| MemoryError::Internal)?,
        )),
        EffectValueKind::Text => Ok(HostValue::Text(
            crate::text_content(heap, handle(word)?)?.to_owned(),
        )),
        EffectValueKind::JsonValue => Ok(HostValue::JsonValue(
            crate::json_document::json_document_text(heap, handle(word)?)?,
        )),
        EffectValueKind::Bytes => Ok(HostValue::Bytes(crate::bytes_content(heap, handle(word)?)?)),
        EffectValueKind::TextList => Ok(HostValue::TextList(crate::host_text_lists::text_list(
            heap,
            handle(word)?,
        )?)),
        EffectValueKind::HttpRequest => Ok(HostValue::HttpRequest(
            crate::http_values::decode_request(heap, handle(word)?)?,
        )),
        EffectValueKind::HttpResponse => Ok(HostValue::HttpResponse(
            crate::http_values::decode_response(heap, handle(word)?)?,
        )),
        EffectValueKind::DateTime => Ok(HostValue::DateTime(
            crate::date_time_values::decode_date_time(heap, handle(word)?)?,
        )),
        _ => Ok(HostValue::Capability(
            crate::capability_token(heap, handle(word)?)?.into(),
        )),
    }
}

pub fn host_reply_words(
    heap: &mut Heap,
    reply: &HostReply,
    signature: (&EffectOperation, u32),
    mut roots: &[Handle],
) -> Result<Vec<u64>, MemoryError> {
    host_reply_words_with_roots(heap, reply, signature, &mut roots)
}

pub fn host_reply_words_with_roots(
    heap: &mut Heap,
    reply: &HostReply,
    signature: (&EffectOperation, u32),
    roots: &mut dyn crate::RootSource,
) -> Result<Vec<u64>, MemoryError> {
    let (operation, type_identity) = signature;
    match reply {
        HostReply::Committed(value) => {
            committed_host_reply_words(heap, value, (operation, type_identity), roots)
        }
        HostReply::Failed(error) | HostReply::Uncertain(error) => {
            if !operation.fallible || error.error().is_none() {
                return Err(MemoryError::Internal);
            }
            let handle = crate::new_text_with_roots(heap, &error.code, false, roots)?;
            Ok(vec![1, u64::from(error.uncertain), u64::from(handle.0)])
        }
    }
}

fn committed_host_reply_words(
    heap: &mut Heap,
    value: &HostValue,
    signature: (&EffectOperation, u32),
    roots: &mut dyn crate::RootSource,
) -> Result<Vec<u64>, MemoryError> {
    let (operation, type_identity) = signature;
    if is_scalar_host_value(value) {
        if let Some(words) = encode_variant(heap, value, (operation, &[]))? {
            return Ok(words);
        }
        let word = encode_value(heap, value, (&[], type_identity))?;
        return Ok(wrap_committed_word(operation, word));
    }
    if let HostValue::Text(text) = value {
        let handle = crate::new_text_with_roots(heap, text, false, roots)?;
        return Ok(if operation.fallible {
            vec![0, 0, u64::from(handle.0)]
        } else {
            vec![u64::from(handle.0)]
        });
    }
    let mut collected = Vec::new();
    roots.collect_roots(&mut collected)?;
    if let Some(words) = encode_variant(heap, value, (operation, &collected))? {
        return Ok(words);
    }
    let word = encode_value(heap, value, (&collected, type_identity))?;
    Ok(wrap_committed_word(operation, word))
}

fn is_scalar_host_value(value: &HostValue) -> bool {
    matches!(
        value,
        HostValue::Integer(_)
            | HostValue::Real(_)
            | HostValue::Boolean(_)
            | HostValue::HttpMethod(_)
            | HostValue::JsonKind(_)
            | HostValue::OptionalBoolean(_)
            | HostValue::OptionalInteger(_)
            | HostValue::OptionalReal(_)
            | HostValue::OptionalText(None)
            | HostValue::OptionalJsonValue(None)
            | HostValue::OptionalDateTime(None)
    )
}

fn wrap_committed_word(operation: &EffectOperation, word: u64) -> Vec<u64> {
    if !operation.fallible {
        return vec![word];
    }
    let reference = !matches!(
        operation.result,
        EffectValueKind::Integer | EffectValueKind::Boolean
    );
    if reference {
        vec![0, 0, word]
    } else {
        vec![0, word, 0]
    }
}

fn encode_variant(
    heap: &mut Heap,
    value: &HostValue,
    allocation: (&EffectOperation, &[Handle]),
) -> Result<Option<Vec<u64>>, MemoryError> {
    let (operation, roots) = allocation;
    let words = match value {
        HostValue::OptionalBoolean(_)
        | HostValue::OptionalInteger(_)
        | HostValue::OptionalReal(_) => scalar_optional_words(value),
        HostValue::OptionalText(Some(value)) => {
            vec![u64::from(crate::new_text(heap, value, false, roots)?.0)]
        }
        HostValue::OptionalText(None)
        | HostValue::OptionalJsonValue(None)
        | HostValue::OptionalDateTime(None) => vec![0],
        HostValue::OptionalDateTime(Some(value)) => {
            vec![u64::from(
                crate::date_time_values::new_date_time(heap, value, roots)?.0,
            )]
        }
        HostValue::OptionalJsonValue(Some(value)) => {
            vec![u64::from(
                crate::json_document::new_json_document(heap, value, roots)?.0,
            )]
        }
        HostValue::JsonResult(JsonResultValue::Value(value)) => {
            let document = crate::json_document::new_json_document(heap, value, roots)?;
            vec![0, 0, 0, 0, u64::from(document.0)]
        }
        HostValue::JsonResult(JsonResultValue::Error(error)) => json_error_words(error)?,
        _ => return Ok(None),
    };
    let words = wrap_fallible_reference(operation, value, words)?;
    if operation.result_cell_count() != words.len() {
        return Err(MemoryError::Internal);
    }
    Ok(Some(words))
}

fn scalar_optional_words(value: &HostValue) -> Vec<u64> {
    match value {
        HostValue::OptionalBoolean(Some(value)) => vec![1, u64::from(*value)],
        HostValue::OptionalBoolean(None) => vec![0, 0],
        HostValue::OptionalInteger(Some(value)) => vec![1, u64::from_ne_bytes(value.to_ne_bytes())],
        HostValue::OptionalInteger(None) => vec![0, 0],
        HostValue::OptionalReal(Some(value)) => vec![1, *value],
        HostValue::OptionalReal(None) => vec![0, 0],
        _ => vec![0, 0],
    }
}

fn wrap_fallible_reference(
    operation: &EffectOperation,
    value: &HostValue,
    words: Vec<u64>,
) -> Result<Vec<u64>, MemoryError> {
    let reference_variant = matches!(
        value,
        HostValue::OptionalText(_)
            | HostValue::OptionalJsonValue(_)
            | HostValue::OptionalDateTime(_)
    );
    if !operation.fallible || !reference_variant {
        return Ok(words);
    }
    let reference = words.first().copied().ok_or(MemoryError::Internal)?;
    Ok(vec![0, 0, reference])
}

fn json_error_words(error: &crate::JsonFailure) -> Result<Vec<u64>, MemoryError> {
    Ok(vec![
        1,
        u64::try_from(json_error_ordinal(&error.code)?).map_err(|_| MemoryError::Internal)?,
        u64::try_from(error.line).map_err(|_| MemoryError::Internal)?,
        u64::try_from(error.column).map_err(|_| MemoryError::Internal)?,
        0,
    ])
}

fn json_error_ordinal(code: &str) -> Result<i64, MemoryError> {
    match code {
        "invalidSyntax" => Ok(0),
        "unexpectedEnd" => Ok(1),
        "duplicateKey" => Ok(2),
        "depthExceeded" => Ok(3),
        "invalidEscape" => Ok(4),
        "trailingContent" => Ok(5),
        _ => Err(MemoryError::Internal),
    }
}

fn encode_value(
    heap: &mut Heap,
    value: &HostValue,
    allocation: (&[Handle], u32),
) -> Result<u64, MemoryError> {
    let (roots, type_identity) = allocation;
    let value = match value {
        HostValue::Integer(value) => return Ok(u64::from_ne_bytes(value.to_ne_bytes())),
        HostValue::HttpMethod(value) => return Ok(value.to_tag()),
        HostValue::JsonKind(value) => return Ok(u64::from(*value)),
        HostValue::Real(value) => return Ok(*value),
        HostValue::Boolean(value) => return Ok(u64::from(*value)),
        HostValue::Text(text) => crate::new_text(heap, text, false, roots)?,
        HostValue::JsonValue(text) => crate::json_document::new_json_document(heap, text, roots)?,
        HostValue::Bytes(bytes) => crate::new_bytes(heap, bytes, roots)?,
        HostValue::HttpRequest(request) => encode_http_request(heap, request, roots)?,
        HostValue::HttpResponse(response) => encode_http_response(heap, response, roots)?,
        HostValue::DateTime(value) => crate::date_time_values::new_date_time(heap, value, roots)?,
        HostValue::JsonResult(_)
        | HostValue::OptionalBoolean(_)
        | HostValue::OptionalInteger(_)
        | HostValue::OptionalReal(_)
        | HostValue::OptionalText(_)
        | HostValue::OptionalJsonValue(_)
        | HostValue::OptionalDateTime(_) => return Err(MemoryError::Internal),
        HostValue::Capability(token) => crate::new_capability(
            heap,
            token.token().map_err(|_| MemoryError::Internal)?,
            roots,
        )?,
        HostValue::TextList(values) => {
            crate::host_text_lists::text_vector(heap, values, (roots, type_identity))?
        }
    };
    Ok(u64::from(value.0))
}

fn encode_http_request(
    heap: &mut Heap,
    request: &crate::HttpRequestValue,
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let bytes = crate::http_values::request_bytes(request)?;
    crate::new_bytes(heap, &bytes, roots)
}

fn encode_http_response(
    heap: &mut Heap,
    response: &crate::HttpResponseValue,
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let bytes = crate::http_values::response_bytes(response)?;
    crate::new_bytes(heap, &bytes, roots)
}

fn handle(word: u64) -> Result<Handle, MemoryError> {
    u32::try_from(word)
        .map(Handle)
        .map_err(|_| MemoryError::Internal)
}
