use crate::heap::{AllocationRequest, RootSource, Shape};
use crate::{Heap, MemoryError};
use pseudolearn_abi::{
    CommonHeader, Handle, LITERAL_STATUS_MASK, STRING_FIXED_WORDS_COUNT, TEXT_ASCII_STATUS_MASK,
};

pub fn new_text(
    heap: &mut Heap,
    text: &str,
    literal: bool,
    mut roots: &[Handle],
) -> Result<Handle, MemoryError> {
    new_text_with_roots(heap, text, literal, &mut roots)
}

pub fn new_text_with_roots(
    heap: &mut Heap,
    text: &str,
    literal: bool,
    roots: &mut dyn RootSource,
) -> Result<Handle, MemoryError> {
    let points = u64::try_from(text.chars().count()).map_err(|_| MemoryError::Resource)?;
    store_text_with_roots(heap, text, (points, literal), roots)
}

pub fn new_ascii_text(
    heap: &mut Heap,
    text: &str,
    literal: bool,
    mut roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let points = u64::try_from(text.len()).map_err(|_| MemoryError::Resource)?;
    store_text_with_roots(heap, text, (points, literal), &mut roots)
}

fn store_text_with_roots(
    heap: &mut Heap,
    text: &str,
    options: (u64, bool),
    roots: &mut dyn RootSource,
) -> Result<Handle, MemoryError> {
    let (points, literal) = options;
    let handle = header_with_roots(heap, points, literal, roots)?;
    let offset = heap.arena.text.len();
    heap.arena
        .text
        .try_reserve(text.len())
        .map_err(|_| MemoryError::Resource)?;
    heap.arena.text.push_str(text);
    finish_header(heap, handle, (offset, text.len()), points)?;
    Ok(handle)
}

pub fn maximum_text_points(heap: &Heap) -> u64 {
    heap.options.cells.saturating_sub(1).saturating_mul(8)
}

pub fn concat_text(
    heap: &mut Heap,
    left: Handle,
    right: Handle,
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    super::concat_parts(
        heap,
        super::TextPart::Text(left),
        super::TextPart::Text(right),
        roots,
    )
}

pub(super) fn header_with_roots(
    heap: &mut Heap,
    points: u64,
    literal: bool,
    roots: &mut dyn RootSource,
) -> Result<Handle, MemoryError> {
    let cells = if literal { 0 } else { text_cells(points)? };
    heap.allocate_with_roots(
        AllocationRequest {
            shape: Shape::Text,
            payload: STRING_FIXED_WORDS_COUNT,
            elements: 0,
            auxiliary: 0,
            cells,
            literal,
        },
        roots,
    )
}

pub fn text_cells(points: u64) -> Result<u64, MemoryError> {
    points
        .div_ceil(8)
        .checked_add(1)
        .ok_or(MemoryError::Resource)
}

pub(super) fn finish_header(
    heap: &mut Heap,
    handle: Handle,
    range: (usize, usize),
    points: u64,
) -> Result<(), MemoryError> {
    let ascii = u64::try_from(range.1).map_err(|_| MemoryError::Resource)? == points;
    let ascii_status = if ascii { TEXT_ASCII_STATUS_MASK } else { 0 };
    let literal_status = if heap.is_literal(handle)? {
        LITERAL_STATUS_MASK
    } else {
        0
    };
    let status = ascii_status | literal_status;
    let [shape_and_flags, identity] = CommonHeader::new(2, status, points).to_words();
    heap.store(handle, 0, shape_and_flags.as_u64())?;
    heap.store(handle, 1, identity.as_u64())?;
    heap.store(
        handle,
        2,
        u64::try_from(range.0).map_err(|_| MemoryError::Resource)?,
    )?;
    heap.store(
        handle,
        3,
        u64::try_from(range.1).map_err(|_| MemoryError::Resource)?,
    )?;
    Ok(())
}
