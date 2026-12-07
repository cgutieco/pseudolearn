#![forbid(unsafe_code)]

use crate::json_number_token::{token_as_integer, token_as_real};
use pseudolearn_runtime::json_document::{
    JsonScalar, json_as_boolean, json_as_text, json_document_text_into, json_keys, json_kind,
    json_length, json_number_token, json_with_element, json_with_field, new_json_scalar,
    render_cells_bound, scalar_cells, splice_cells_bound,
};
use pseudolearn_runtime::{EffectOperation, EffectValueKind, Handle, Heap, HostValue, MemoryError};

const STACK_TEXT_LIMIT: usize = 256;

pub struct LocalJsonBuildCall<'call> {
    receiver: Handle,
    operation: &'call EffectOperation,
    arguments: &'call [u64],
    roots: &'call [Handle],
}

impl<'call> LocalJsonBuildCall<'call> {
    pub fn new(
        receiver: Handle,
        operation: &'call EffectOperation,
        arguments: &'call [u64],
        roots: &'call [Handle],
    ) -> Self {
        Self {
            receiver,
            operation,
            arguments,
            roots,
        }
    }
}

pub fn is_local_json_build(operation: &EffectOperation) -> bool {
    operation.family == "json"
        && matches!(
            operation.identity,
            "json_null"
                | "json_boolean"
                | "json_integer"
                | "json_real"
                | "json_string"
                | "json_array"
                | "json_object"
                | "json_with_field"
                | "json_with_element"
                | "json_text"
        )
}

pub fn local_json_build_cells(
    heap: &Heap,
    receiver: Handle,
    operation: &EffectOperation,
    arguments: &[u64],
) -> Option<u64> {
    if !is_local_json_build(operation) {
        return None;
    }
    match operation.identity {
        "json_null" | "json_array" | "json_object" => scalar_cells(0),
        "json_boolean" => scalar_cells(5),
        "json_integer" => scalar_cells(24),
        "json_real" => scalar_cells(32),
        "json_string" => string_cells(heap, arguments),
        "json_with_field" => with_field_cells(heap, receiver, arguments),
        "json_with_element" => with_element_cells(heap, receiver, arguments),
        "json_text" => render_text_cells(heap, arguments),
        _ => None,
    }
}

fn string_cells(heap: &Heap, arguments: &[u64]) -> Option<u64> {
    let [word] = arguments else {
        return None;
    };
    let handle = Handle(u32::try_from(*word).ok()?);
    scalar_cells(pseudolearn_runtime::text_content(heap, handle).ok()?.len())
}

fn with_field_cells(heap: &Heap, receiver: Handle, arguments: &[u64]) -> Option<u64> {
    let [name_word, value_word] = arguments else {
        return None;
    };
    let name = Handle(u32::try_from(*name_word).ok()?);
    let value = Handle(u32::try_from(*value_word).ok()?);
    let name_bytes = pseudolearn_runtime::text_content(heap, name).ok()?.len();
    splice_cells_bound(heap, receiver, value, name_bytes)
}

fn with_element_cells(heap: &Heap, receiver: Handle, arguments: &[u64]) -> Option<u64> {
    let [element_word] = arguments else {
        return None;
    };
    let element = Handle(u32::try_from(*element_word).ok()?);
    splice_cells_bound(heap, receiver, element, 0)
}

fn render_text_cells(heap: &Heap, arguments: &[u64]) -> Option<u64> {
    let [document_word] = arguments else {
        return None;
    };
    let document = Handle(u32::try_from(*document_word).ok()?);
    render_cells_bound(heap, document)
}

pub fn local_json_build(
    heap: &mut Heap,
    call: LocalJsonBuildCall<'_>,
) -> Result<Option<u64>, MemoryError> {
    let LocalJsonBuildCall {
        receiver,
        operation,
        arguments,
        roots,
    } = call;
    if !is_local_json_build(operation) {
        return Ok(None);
    }
    let handle = match operation.identity {
        "json_null" => empty_scalar(heap, arguments, JsonScalar::Null, roots)?,
        "json_array" => empty_scalar(heap, arguments, JsonScalar::EmptyArray, roots)?,
        "json_object" => empty_scalar(heap, arguments, JsonScalar::EmptyObject, roots)?,
        "json_boolean" => boolean_scalar(heap, arguments, roots)?,
        "json_integer" => integer_scalar(heap, arguments, roots)?,
        "json_real" => real_scalar(heap, arguments, roots)?,
        "json_string" => string_scalar(heap, arguments, roots)?,
        "json_with_field" => with_field_operation(heap, receiver, arguments, roots)?,
        "json_with_element" => with_element_operation(heap, receiver, arguments, roots)?,
        "json_text" => render_text_operation(heap, arguments, roots)?,
        _ => return Ok(None),
    };
    Ok(Some(u64::from(handle.0)))
}

fn empty_scalar(
    heap: &mut Heap,
    arguments: &[u64],
    scalar: JsonScalar<'_>,
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    if !arguments.is_empty() {
        return Err(MemoryError::Internal);
    }
    new_json_scalar(heap, scalar, roots)
}

fn boolean_scalar(
    heap: &mut Heap,
    arguments: &[u64],
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let [word] = arguments else {
        return Err(MemoryError::Internal);
    };
    new_json_scalar(heap, JsonScalar::Boolean(*word != 0), roots)
}

fn integer_scalar(
    heap: &mut Heap,
    arguments: &[u64],
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let [word] = arguments else {
        return Err(MemoryError::Internal);
    };
    let signed = i64::from_ne_bytes(word.to_ne_bytes());
    new_json_scalar(heap, JsonScalar::Integer(signed), roots)
}

fn real_scalar(
    heap: &mut Heap,
    arguments: &[u64],
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let [word] = arguments else {
        return Err(MemoryError::Internal);
    };
    let float_value = f64::from_bits(*word);
    new_json_scalar(heap, JsonScalar::Real(float_value), roots)
}

fn string_scalar(
    heap: &mut Heap,
    arguments: &[u64],
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let [word] = arguments else {
        return Err(MemoryError::Internal);
    };
    let text_handle = Handle(u32::try_from(*word).map_err(|_| MemoryError::Internal)?);
    let length = pseudolearn_runtime::text_content(heap, text_handle)?.len();
    if length <= STACK_TEXT_LIMIT {
        let mut storage = [0_u8; STACK_TEXT_LIMIT];
        let bytes = pseudolearn_runtime::text_content(heap, text_handle)?.as_bytes();
        let target = storage.get_mut(..length).ok_or(MemoryError::Internal)?;
        target.copy_from_slice(bytes);
        let text = std::str::from_utf8(target).map_err(|_| MemoryError::Internal)?;
        return new_json_scalar(heap, JsonScalar::Text(text), roots);
    }
    let owned = pseudolearn_runtime::text_content(heap, text_handle)?.to_owned();
    new_json_scalar(heap, JsonScalar::Text(&owned), roots)
}

fn with_field_operation(
    heap: &mut Heap,
    receiver: Handle,
    arguments: &[u64],
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let [name_word, value_word] = arguments else {
        return Err(MemoryError::Internal);
    };
    let name_handle = Handle(u32::try_from(*name_word).map_err(|_| MemoryError::Internal)?);
    let value_handle = Handle(u32::try_from(*value_word).map_err(|_| MemoryError::Internal)?);
    let length = pseudolearn_runtime::text_content(heap, name_handle)?.len();
    if length <= STACK_TEXT_LIMIT {
        let mut storage = [0_u8; STACK_TEXT_LIMIT];
        let bytes = pseudolearn_runtime::text_content(heap, name_handle)?.as_bytes();
        let target = storage.get_mut(..length).ok_or(MemoryError::Internal)?;
        target.copy_from_slice(bytes);
        let name = std::str::from_utf8(target).map_err(|_| MemoryError::Internal)?;
        return json_with_field(heap, receiver, (name, value_handle), roots);
    }
    let owned = pseudolearn_runtime::text_content(heap, name_handle)?.to_owned();
    json_with_field(heap, receiver, (&owned, value_handle), roots)
}

fn with_element_operation(
    heap: &mut Heap,
    receiver: Handle,
    arguments: &[u64],
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let [element_word] = arguments else {
        return Err(MemoryError::Internal);
    };
    let element_handle = Handle(u32::try_from(*element_word).map_err(|_| MemoryError::Internal)?);
    json_with_element(heap, receiver, element_handle, roots)
}

fn render_text_operation(
    heap: &mut Heap,
    arguments: &[u64],
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let [document_word] = arguments else {
        return Err(MemoryError::Internal);
    };
    let document = Handle(u32::try_from(*document_word).map_err(|_| MemoryError::Internal)?);
    let mut rendered = Vec::new();
    json_document_text_into(heap, document, &mut rendered)?;
    let text = std::str::from_utf8(&rendered).map_err(|_| MemoryError::Internal)?;
    pseudolearn_runtime::new_text(heap, text, false, roots)
}

pub fn local_json_query(
    heap: &Heap,
    receiver: Handle,
    operation: &EffectOperation,
) -> Result<Option<HostValue>, MemoryError> {
    if operation.family != "json" || operation.receiver != Some(EffectValueKind::JsonValue) {
        return Ok(None);
    }
    let value = match operation.identity {
        "json_kind" => HostValue::JsonKind(json_kind(heap, receiver)?.tag()),
        "json_as_boolean" => HostValue::OptionalBoolean(json_as_boolean(heap, receiver)?),
        "json_as_integer" => HostValue::OptionalInteger(query_integer(heap, receiver)?),
        "json_as_real" => HostValue::OptionalReal(query_real(heap, receiver)?),
        "json_as_text" => HostValue::OptionalText(json_as_text(heap, receiver)?),
        "json_length" => HostValue::Integer(json_length(heap, receiver)?),
        "json_keys" => HostValue::TextList(json_keys(heap, receiver)?),
        _ => return Ok(None),
    };
    Ok(Some(value))
}

fn query_integer(heap: &Heap, receiver: Handle) -> Result<Option<i64>, MemoryError> {
    let Some(token) = json_number_token(heap, receiver)? else {
        return Ok(None);
    };
    token_as_integer(&token)
}

fn query_real(heap: &Heap, receiver: Handle) -> Result<Option<u64>, MemoryError> {
    let Some(token) = json_number_token(heap, receiver)? else {
        return Ok(None);
    };
    token_as_real(&token)
}
