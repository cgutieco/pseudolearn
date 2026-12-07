use crate::collection::number;
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::DictionaryLayout;
use pseudolearn_abi::dictionary_layout::DICTIONARY_INDEX_CAPACITY_OFFSET;

const MINIMUM_INDEX_CAPACITY: u64 = 8;

pub(super) fn minimum_index_capacity(entries: u32) -> Result<u32, MemoryError> {
    let index_capacity = covering(MINIMUM_INDEX_CAPACITY, u64::from(entries))?;
    u32::try_from(index_capacity).map_err(|_| MemoryError::CollectionLimit)
}

pub(super) fn planned_index_capacity(
    heap: &Heap,
    handle: Handle,
    used: u32,
) -> Result<u64, MemoryError> {
    let current = u64::from(number(heap, handle, DICTIONARY_INDEX_CAPACITY_OFFSET)?);
    let entries = u64::from(used)
        .checked_add(1)
        .ok_or(MemoryError::Internal)?;
    covering(current.max(MINIMUM_INDEX_CAPACITY), entries)
}

pub(super) fn entry_ceiling(
    heap: &Heap,
    layout: DictionaryLayout,
    index_floor: u32,
) -> Result<u32, MemoryError> {
    let words = heap.options.cells.min(u64::from(u32::MAX));
    let entries = heap.options.cells.min(u64::from(u32::MAX - 2));
    let entry_words = layout
        .storage_words(1, 0)
        .filter(|width| *width > 0)
        .ok_or(MemoryError::CollectionLimit)?;
    let mut ceiling = 0_u64;
    let mut index_capacity = u64::from(index_floor).max(MINIMUM_INDEX_CAPACITY);
    while let Some(remaining) = words.checked_sub(index_capacity) {
        let stored = remaining
            .checked_div(entry_words)
            .ok_or(MemoryError::Internal)?;
        ceiling = ceiling.max(stored.min(loaded(index_capacity)?));
        index_capacity = index_capacity.checked_mul(2).ok_or(MemoryError::Internal)?;
    }
    u32::try_from(ceiling.min(entries)).map_err(|_| MemoryError::Internal)
}

pub(super) fn doubled(current: u32) -> u64 {
    if current == 0 {
        1
    } else {
        u64::from(current).saturating_mul(2)
    }
}

fn covering(floor: u64, entries: u64) -> Result<u64, MemoryError> {
    let mut index_capacity = floor;
    while entries > loaded(index_capacity)? {
        index_capacity = index_capacity
            .checked_mul(2)
            .ok_or(MemoryError::CollectionLimit)?;
    }
    Ok(index_capacity)
}

fn loaded(index_capacity: u64) -> Result<u64, MemoryError> {
    index_capacity
        .checked_mul(3)
        .and_then(|scaled| scaled.checked_div(4))
        .ok_or(MemoryError::CollectionLimit)
}
