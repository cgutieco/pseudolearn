use super::buffer;
use crate::text::compare_text;
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::vector_layout::{COLLECTION_BUFFER_OFFSET, COLLECTION_REFERENCES_OFFSET};
use std::cmp::Ordering;

pub(super) fn merge_string_pass(
    heap: &mut Heap,
    pair: (Handle, Handle),
    dimensions: (usize, usize),
) -> Result<(), MemoryError> {
    let (length, width) = dimensions;
    let source_bank = buffer(heap, pair.0, COLLECTION_REFERENCES_OFFSET)?;
    let scratch_bank = buffer(heap, pair.1, COLLECTION_REFERENCES_OFFSET)?;
    let source_start = bank_start(source_bank)?;
    let scratch_start = bank_start(scratch_bank)?;
    let source_end = source_start
        .checked_add(length)
        .ok_or(MemoryError::Internal)?;
    let scratch_end = scratch_start
        .checked_add(length)
        .ok_or(MemoryError::Internal)?;
    if source_end > heap.used || scratch_end > heap.used {
        return Err(MemoryError::Internal);
    }
    let mut merged = Vec::new();
    merged
        .try_reserve_exact(length)
        .map_err(|_| MemoryError::Resource)?;
    let mut start = 0_usize;
    while start < length {
        let middle = start.saturating_add(width).min(length);
        let end = middle.saturating_add(width).min(length);
        merge_string_run(heap, source_start, (start, middle, end), &mut merged)?;
        start = end;
    }
    let target = heap
        .words
        .get_mut(scratch_start..scratch_end)
        .ok_or(MemoryError::Internal)?;
    target.copy_from_slice(&merged);
    Ok(())
}

fn merge_string_run(
    heap: &Heap,
    source_start: usize,
    bounds: (usize, usize, usize),
    merged: &mut Vec<u64>,
) -> Result<(), MemoryError> {
    let (start, middle, end) = bounds;
    let mut left = start;
    let mut right = middle;
    while left < middle && right < end {
        let left_word = *heap
            .words
            .get(source_start.saturating_add(left))
            .ok_or(MemoryError::Internal)?;
        let right_word = *heap
            .words
            .get(source_start.saturating_add(right))
            .ok_or(MemoryError::Internal)?;
        let left_handle = Handle(u32::try_from(left_word).map_err(|_| MemoryError::Internal)?);
        let right_handle = Handle(u32::try_from(right_word).map_err(|_| MemoryError::Internal)?);
        if compare_text(heap, left_handle, right_handle)? != Ordering::Greater {
            merged.push(left_word);
            left = left.saturating_add(1);
        } else {
            merged.push(right_word);
            right = right.saturating_add(1);
        }
    }
    extend_string_tail(heap, source_start, (left, middle), merged)?;
    extend_string_tail(heap, source_start, (right, end), merged)
}

fn extend_string_tail(
    heap: &Heap,
    source_start: usize,
    range: (usize, usize),
    merged: &mut Vec<u64>,
) -> Result<(), MemoryError> {
    if range.0 >= range.1 {
        return Ok(());
    }
    let from = heap
        .words
        .get(source_start.saturating_add(range.0)..source_start.saturating_add(range.1))
        .ok_or(MemoryError::Internal)?;
    merged.extend_from_slice(from);
    Ok(())
}

fn bank_start(bank: Handle) -> Result<usize, MemoryError> {
    if bank.is_absent() {
        return Err(MemoryError::Internal);
    }
    usize::try_from(bank.0)
        .ok()
        .and_then(|address| address.checked_add(COLLECTION_BUFFER_OFFSET))
        .ok_or(MemoryError::Internal)
}
