use super::heap::{read_node, read_text, view_parts};
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::json_layout::JsonNodeKind;

pub fn json_kind(heap: &Heap, document: Handle) -> Result<JsonNodeKind, MemoryError> {
    let (block, node_index) = view_parts(heap, document)?;
    Ok(read_node(heap, block, node_index)?.kind)
}

pub fn json_as_boolean(heap: &Heap, document: Handle) -> Result<Option<bool>, MemoryError> {
    let (block, node_index) = view_parts(heap, document)?;
    let node = read_node(heap, block, node_index)?;
    if node.kind != JsonNodeKind::Boolean {
        return Ok(None);
    }
    match read_text(heap, block, node.value_offset, node.value_length)?.as_str() {
        "true" => Ok(Some(true)),
        "false" => Ok(Some(false)),
        _ => Err(MemoryError::Internal),
    }
}

pub fn json_number_token(heap: &Heap, document: Handle) -> Result<Option<String>, MemoryError> {
    let (block, node_index) = view_parts(heap, document)?;
    let node = read_node(heap, block, node_index)?;
    if node.kind != JsonNodeKind::Number {
        return Ok(None);
    }
    read_text(heap, block, node.value_offset, node.value_length).map(Some)
}

pub fn json_as_text(heap: &Heap, document: Handle) -> Result<Option<String>, MemoryError> {
    let (block, node_index) = view_parts(heap, document)?;
    let node = read_node(heap, block, node_index)?;
    if node.kind != JsonNodeKind::String {
        return Ok(None);
    }
    read_text(heap, block, node.value_offset, node.value_length).map(Some)
}

pub fn json_length(heap: &Heap, document: Handle) -> Result<i64, MemoryError> {
    let (block, node_index) = view_parts(heap, document)?;
    let node = read_node(heap, block, node_index)?;
    if !matches!(node.kind, JsonNodeKind::Array | JsonNodeKind::Object) {
        return Ok(0);
    }
    i64::try_from(node.child_count).map_err(|_| MemoryError::Resource)
}

pub fn json_keys(heap: &Heap, document: Handle) -> Result<Vec<String>, MemoryError> {
    let (block, node_index) = view_parts(heap, document)?;
    let node = read_node(heap, block, node_index)?;
    if node.kind != JsonNodeKind::Object {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    names
        .try_reserve_exact(node.child_count)
        .map_err(|_| MemoryError::Resource)?;
    let mut child = node.first_child;
    for _ in 0..node.child_count {
        let child_index = child.ok_or(MemoryError::Internal)?;
        let child_node = read_node(heap, block, child_index)?;
        names.push(read_text(
            heap,
            block,
            child_node.name_offset,
            child_node.name_length,
        )?);
        child = child_node.next_sibling;
    }
    Ok(names)
}
