use super::JsonNode;
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::json_layout::JsonNodeKind;
use std::io::{Cursor, Write};

pub enum JsonScalar<'text> {
    Null,
    Boolean(bool),
    Integer(i64),
    Real(f64),
    Text(&'text str),
    EmptyArray,
    EmptyObject,
}

pub fn scalar_cells(text_length: usize) -> Option<u64> {
    let text_words = text_length.checked_add(7)?.checked_div(8)?;
    u64::try_from(text_words).ok()?.checked_add(2)
}

pub fn new_json_scalar(
    heap: &mut Heap,
    scalar: JsonScalar<'_>,
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    match scalar {
        JsonScalar::Null => allocate_empty(heap, JsonNodeKind::Null, roots),
        JsonScalar::EmptyArray => allocate_empty(heap, JsonNodeKind::Array, roots),
        JsonScalar::EmptyObject => allocate_empty(heap, JsonNodeKind::Object, roots),
        JsonScalar::Boolean(value) => {
            let bytes = if value {
                b"true".as_slice()
            } else {
                b"false".as_slice()
            };
            allocate_valued(heap, JsonNodeKind::Boolean, bytes, roots)
        }
        JsonScalar::Integer(value) => allocate_integer(heap, value, roots),
        JsonScalar::Real(value) => allocate_real(heap, value, roots),
        JsonScalar::Text(value) => {
            allocate_valued(heap, JsonNodeKind::String, value.as_bytes(), roots)
        }
    }
}

fn allocate_empty(
    heap: &mut Heap,
    kind: JsonNodeKind,
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let node = JsonNode {
        kind,
        first_child: None,
        child_count: 0,
        next_sibling: None,
        name_offset: 0,
        name_length: 0,
        value_offset: 0,
        value_length: 0,
    };
    let block = super::flat_store::allocate_block(heap, &[node], &[], roots)?;
    super::heap::new_view(heap, block, 0, roots)
}

fn allocate_valued(
    heap: &mut Heap,
    kind: JsonNodeKind,
    bytes: &[u8],
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let node = JsonNode {
        kind,
        first_child: None,
        child_count: 0,
        next_sibling: None,
        name_offset: 0,
        name_length: 0,
        value_offset: 0,
        value_length: bytes.len(),
    };
    let block = super::flat_store::allocate_block(heap, &[node], bytes, roots)?;
    super::heap::new_view(heap, block, 0, roots)
}

fn allocate_integer(heap: &mut Heap, value: i64, roots: &[Handle]) -> Result<Handle, MemoryError> {
    let mut storage = [0_u8; 32];
    let written = {
        let mut cursor = Cursor::new(storage.as_mut_slice());
        write!(&mut cursor, "{value}").map_err(|_| MemoryError::Internal)?;
        usize::try_from(cursor.position()).map_err(|_| MemoryError::Internal)?
    };
    let bytes = storage.get(..written).ok_or(MemoryError::Internal)?;
    allocate_valued(heap, JsonNodeKind::Number, bytes, roots)
}

fn allocate_real(heap: &mut Heap, value: f64, roots: &[Handle]) -> Result<Handle, MemoryError> {
    let number = serde_json::Number::from_f64(value).ok_or(MemoryError::Internal)?;
    let mut storage = [0_u8; 64];
    let written = {
        let mut cursor = Cursor::new(storage.as_mut_slice());
        serde_json::to_writer(&mut cursor, &number).map_err(|_| MemoryError::Internal)?;
        usize::try_from(cursor.position()).map_err(|_| MemoryError::Internal)?
    };
    let bytes = storage.get(..written).ok_or(MemoryError::Internal)?;
    allocate_valued(heap, JsonNodeKind::Number, bytes, roots)
}
