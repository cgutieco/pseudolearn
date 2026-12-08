mod compact;
mod create;
mod parts;

#[cfg(test)]
mod compact_tests;
#[cfg(test)]
mod compare_tests;
#[cfg(test)]
mod indexed_tests;

use crate::{Heap, MemoryError};
use pseudolearn_abi::{
    Handle, STRING_ARENA_BYTE_COUNT_WORD_OFFSET, STRING_ARENA_BYTE_OFFSET_WORD_OFFSET,
};

pub use compact::TextCompaction;
pub use create::{
    concat_text, maximum_text_points, new_ascii_text, new_text, new_text_with_roots, text_cells,
};
pub use parts::{TextPart, concat_cells, concat_parts, concat_parts_with_roots};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct TextArena {
    pub text: String,
    pub breadcrumbs: std::collections::BTreeMap<usize, Breadcrumbs>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Breadcrumbs {
    pub positions: Vec<usize>,
    pub handle: Handle,
    pub capacity: usize,
}

pub fn text_content(heap: &Heap, handle: Handle) -> Result<&str, MemoryError> {
    text_length(heap, handle)?;
    let start = usize::try_from(heap.word(handle, STRING_ARENA_BYTE_OFFSET_WORD_OFFSET)?)
        .map_err(|_| MemoryError::Internal)?;
    let length = usize::try_from(heap.word(handle, STRING_ARENA_BYTE_COUNT_WORD_OFFSET)?)
        .map_err(|_| MemoryError::Internal)?;
    heap.arena
        .text
        .get(start..start.checked_add(length).ok_or(MemoryError::Internal)?)
        .ok_or(MemoryError::Internal)
}

pub fn text_length(heap: &Heap, handle: Handle) -> Result<u64, MemoryError> {
    if handle.is_absent() {
        return Err(MemoryError::Uninitialized);
    }
    if heap.word(handle, 0)? & 0xffff_ffff != 2 {
        return Err(MemoryError::Internal);
    }
    heap.word(handle, 1)
}

pub fn compare_text(
    heap: &Heap,
    left: Handle,
    right: Handle,
) -> Result<std::cmp::Ordering, MemoryError> {
    Ok(text_content(heap, left)?
        .as_bytes()
        .cmp(text_content(heap, right)?.as_bytes()))
}

pub use indexed::text_character;
mod indexed;
