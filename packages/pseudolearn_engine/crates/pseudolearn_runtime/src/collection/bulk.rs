use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::vector_layout::COLLECTION_BUFFER_OFFSET;

pub(crate) fn copy_elements(
    heap: &mut Heap,
    source: (Handle, u32),
    destination: (Handle, u32),
    count_and_width: (u32, u32),
) -> Result<(), MemoryError> {
    let (count, width) = count_and_width;
    if count == 0 || width == 0 {
        return Ok(());
    }
    let words = word_span(count, width)?;
    let source_start = element_offset(source.0, source.1, width)?;
    let destination_start = element_offset(destination.0, destination.1, width)?;
    let source_end = source_start
        .checked_add(words)
        .ok_or(MemoryError::Internal)?;
    let destination_end = destination_start
        .checked_add(words)
        .ok_or(MemoryError::Internal)?;
    if source_end > heap.used || destination_end > heap.used {
        return Err(MemoryError::Internal);
    }
    if source.0 == destination.0 {
        let active = heap
            .words
            .get_mut(..heap.used)
            .ok_or(MemoryError::Internal)?;
        active.copy_within(source_start..source_end, destination_start);
        return Ok(());
    }
    copy_disjoint(
        heap,
        (source_start, source_end),
        (destination_start, destination_end),
    )
}

fn copy_disjoint(
    heap: &mut Heap,
    source: (usize, usize),
    destination: (usize, usize),
) -> Result<(), MemoryError> {
    let (source_start, source_end) = source;
    let (destination_start, destination_end) = destination;
    if source_end <= destination_start {
        let (left, right) = heap
            .words
            .split_at_mut_checked(destination_start)
            .ok_or(MemoryError::Internal)?;
        let from = left
            .get(source_start..source_end)
            .ok_or(MemoryError::Internal)?;
        let span = destination_end
            .checked_sub(destination_start)
            .ok_or(MemoryError::Internal)?;
        let target = right.get_mut(..span).ok_or(MemoryError::Internal)?;
        target.copy_from_slice(from);
        return Ok(());
    }
    if destination_end <= source_start {
        let (left, right) = heap
            .words
            .split_at_mut_checked(source_start)
            .ok_or(MemoryError::Internal)?;
        let target = left
            .get_mut(destination_start..destination_end)
            .ok_or(MemoryError::Internal)?;
        let span = source_end
            .checked_sub(source_start)
            .ok_or(MemoryError::Internal)?;
        let from = right.get(..span).ok_or(MemoryError::Internal)?;
        target.copy_from_slice(from);
        return Ok(());
    }
    Err(MemoryError::Internal)
}

pub(crate) fn swap_elements(
    heap: &mut Heap,
    handle: Handle,
    pair: (u32, u32),
    width: u32,
) -> Result<(), MemoryError> {
    if width == 0 || pair.0 == pair.1 {
        return Ok(());
    }
    let span = usize::try_from(width).map_err(|_| MemoryError::Internal)?;
    let (first_index, second_index) = if pair.0 < pair.1 {
        (pair.0, pair.1)
    } else {
        (pair.1, pair.0)
    };
    let first_start = element_offset(handle, first_index, width)?;
    let first_end = first_start.checked_add(span).ok_or(MemoryError::Internal)?;
    let second_start = element_offset(handle, second_index, width)?;
    let second_end = second_start
        .checked_add(span)
        .ok_or(MemoryError::Internal)?;
    if first_end > second_start || second_end > heap.used {
        return Err(MemoryError::Internal);
    }
    let (left, right) = heap
        .words
        .split_at_mut_checked(second_start)
        .ok_or(MemoryError::Internal)?;
    let first = left
        .get_mut(first_start..first_end)
        .ok_or(MemoryError::Internal)?;
    let second = right.get_mut(..span).ok_or(MemoryError::Internal)?;
    first.swap_with_slice(second);
    Ok(())
}

pub(crate) fn fill_words(
    heap: &mut Heap,
    handle: Handle,
    range: (u32, u32),
    value: u64,
) -> Result<(), MemoryError> {
    if range.0 >= range.1 {
        return Ok(());
    }
    let start = element_offset(handle, range.0, 1)?;
    let end = element_offset(handle, range.1, 1)?;
    if end > heap.used {
        return Err(MemoryError::Internal);
    }
    let slice = heap
        .words
        .get_mut(start..end)
        .ok_or(MemoryError::Internal)?;
    slice.fill(value);
    Ok(())
}

pub(crate) fn write_element_slice(
    heap: &mut Heap,
    handle: Handle,
    index: u32,
    words: &[u64],
) -> Result<(), MemoryError> {
    if words.is_empty() {
        return Ok(());
    }
    let width = u32::try_from(words.len()).map_err(|_| MemoryError::Internal)?;
    let start = element_offset(handle, index, width)?;
    let end = start
        .checked_add(words.len())
        .ok_or(MemoryError::Internal)?;
    if end > heap.used {
        return Err(MemoryError::Internal);
    }
    let target = heap
        .words
        .get_mut(start..end)
        .ok_or(MemoryError::Internal)?;
    target.copy_from_slice(words);
    Ok(())
}

fn word_span(count: u32, width: u32) -> Result<usize, MemoryError> {
    usize::try_from(count)
        .ok()
        .and_then(|count| {
            usize::try_from(width)
                .ok()
                .and_then(|width| count.checked_mul(width))
        })
        .ok_or(MemoryError::Internal)
}

fn element_offset(handle: Handle, index: u32, width: u32) -> Result<usize, MemoryError> {
    if handle.is_absent() {
        return Err(MemoryError::Internal);
    }
    let base = usize::try_from(handle.0)
        .ok()
        .and_then(|address| address.checked_add(COLLECTION_BUFFER_OFFSET))
        .ok_or(MemoryError::Internal)?;
    let delta = word_span(index, width)?;
    base.checked_add(delta).ok_or(MemoryError::Internal)
}

#[cfg(test)]
#[path = "bulk_tests.rs"]
mod tests;
