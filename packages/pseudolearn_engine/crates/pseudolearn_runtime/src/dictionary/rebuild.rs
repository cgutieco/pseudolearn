use super::capacity;
use crate::collection::bulk;
use crate::collection::storage::{allocate_buffer, read_word, write_word};
use crate::collection::{self, buffer, collection_length, number};
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::DictionaryLayout;
use pseudolearn_abi::dictionary_layout::{
    DICTIONARY_EMPTY_INDEX, DICTIONARY_HASHES_OFFSET, DICTIONARY_INDEX_CAPACITY_OFFSET,
    DICTIONARY_INDEX_OFFSET, DICTIONARY_KEYS_OFFSET, DICTIONARY_OCCUPIED_OFFSET,
    DICTIONARY_USED_OFFSET,
};
use pseudolearn_abi::vector_layout::{
    COLLECTION_CAPACITY_OFFSET, COLLECTION_REFERENCES_OFFSET, COLLECTION_SCALARS_OFFSET,
};

struct Buffers {
    scalars: Handle,
    references: Handle,
    keys: Handle,
    hashes: Handle,
    occupied: Handle,
    index: Handle,
}

pub(super) fn grow(heap: &mut Heap, handle: Handle, needed: u32) -> Result<(), MemoryError> {
    let layout = super::layout(heap, handle)?;
    let minimum = capacity::minimum_index_capacity(needed)?;
    collection::limit(heap, needed, storage(layout, needed, minimum)?)?;
    let used = number(heap, handle, DICTIONARY_USED_OFFSET)?;
    let current = collection::capacity(heap, handle)?;
    let planned = capacity::planned_index_capacity(heap, handle, used)?;
    if used < current
        && u64::from(number(heap, handle, DICTIONARY_INDEX_CAPACITY_OFFSET)?) == planned
    {
        return Ok(());
    }
    let index_capacity = fitting_index(heap, (layout, needed), planned).unwrap_or(minimum);
    let wanted = if used < current {
        u64::from(current)
    } else {
        capacity::doubled(current)
    };
    let ceiling = capacity::entry_ceiling(heap, layout, index_capacity)?;
    let chosen =
        u32::try_from(wanted.min(u64::from(ceiling))).map_err(|_| MemoryError::Internal)?;
    rebuild(heap, handle, (chosen, index_capacity), None)
}

fn fitting_index(heap: &Heap, target: (DictionaryLayout, u32), planned: u64) -> Option<u32> {
    let (layout, needed) = target;
    let planned = u32::try_from(planned).ok()?;
    let words = layout.storage_words(needed, planned)?;
    collection::limit(heap, needed, words)
        .ok()
        .map(|()| planned)
}

fn storage(layout: DictionaryLayout, entries: u32, index: u32) -> Result<u64, MemoryError> {
    layout
        .storage_words(entries, index)
        .ok_or(MemoryError::CollectionLimit)
}

pub(super) fn without(heap: &mut Heap, handle: Handle, position: u32) -> Result<(), MemoryError> {
    let length = collection_length(heap, handle)?;
    if length == 1 {
        return rebuild(heap, handle, (0, 0), Some(position));
    }
    compact(heap, handle, position)
}

fn current_buffers(heap: &Heap, handle: Handle) -> Result<Buffers, MemoryError> {
    Ok(Buffers {
        scalars: buffer(heap, handle, COLLECTION_SCALARS_OFFSET)?,
        references: buffer(heap, handle, COLLECTION_REFERENCES_OFFSET)?,
        keys: buffer(heap, handle, DICTIONARY_KEYS_OFFSET)?,
        hashes: buffer(heap, handle, DICTIONARY_HASHES_OFFSET)?,
        occupied: buffer(heap, handle, DICTIONARY_OCCUPIED_OFFSET)?,
        index: buffer(heap, handle, DICTIONARY_INDEX_OFFSET)?,
    })
}

fn compact(heap: &mut Heap, handle: Handle, excluded: u32) -> Result<(), MemoryError> {
    let buffers = current_buffers(heap, handle)?;
    let used = number(heap, handle, DICTIONARY_USED_OFFSET)?;
    let index_capacity = number(heap, handle, DICTIONARY_INDEX_CAPACITY_OFFSET)?;
    let layout = super::layout(heap, handle)?.value;
    bulk::fill_words(
        heap,
        buffers.index,
        (0, index_capacity),
        u64::from(DICTIONARY_EMPTY_INDEX),
    )?;
    let mut destination = 0_u32;
    for source in 0..used {
        if source == excluded || read_word(heap, buffers.occupied, u64::from(source))? == 0 {
            continue;
        }
        if destination != source {
            move_entry(heap, &buffers, (source, destination), layout)?;
        }
        let hash = read_word(heap, buffers.hashes, u64::from(destination))?;
        super::index::insert_into(heap, buffers.index, index_capacity, (destination, hash))?;
        destination = destination.checked_add(1).ok_or(MemoryError::Internal)?;
    }
    zero_tail(heap, &buffers, (destination, used), layout)?;
    heap.store(handle, DICTIONARY_USED_OFFSET, u64::from(destination))
}

fn move_entry(
    heap: &mut Heap,
    buffers: &Buffers,
    positions: (u32, u32),
    layout: pseudolearn_abi::VectorLayout,
) -> Result<(), MemoryError> {
    let (source, destination) = positions;
    bulk::copy_elements(
        heap,
        (buffers.scalars, source),
        (buffers.scalars, destination),
        (1, layout.scalar_words),
    )?;
    bulk::copy_elements(
        heap,
        (buffers.references, source),
        (buffers.references, destination),
        (1, layout.reference_words),
    )?;
    let key = read_word(heap, buffers.keys, u64::from(source))?;
    let hash = read_word(heap, buffers.hashes, u64::from(source))?;
    write_word(heap, buffers.keys, u64::from(destination), key)?;
    write_word(heap, buffers.hashes, u64::from(destination), hash)?;
    write_word(heap, buffers.occupied, u64::from(destination), 1)
}

fn zero_tail(
    heap: &mut Heap,
    buffers: &Buffers,
    range: (u32, u32),
    layout: pseudolearn_abi::VectorLayout,
) -> Result<(), MemoryError> {
    if range.0 >= range.1 {
        return Ok(());
    }
    zero_bank(heap, buffers.scalars, range, layout.scalar_words)?;
    zero_bank(heap, buffers.references, range, layout.reference_words)?;
    bulk::fill_words(heap, buffers.keys, range, 0)?;
    bulk::fill_words(heap, buffers.hashes, range, 0)?;
    bulk::fill_words(heap, buffers.occupied, range, 0)
}

fn zero_bank(
    heap: &mut Heap,
    bank: Handle,
    range: (u32, u32),
    width: u32,
) -> Result<(), MemoryError> {
    if width == 0 {
        return Ok(());
    }
    let start = range.0.checked_mul(width).ok_or(MemoryError::Internal)?;
    let end = range.1.checked_mul(width).ok_or(MemoryError::Internal)?;
    bulk::fill_words(heap, bank, (start, end), 0)
}

fn allocate(heap: &mut Heap, handle: Handle, capacity: (u32, u32)) -> Result<Buffers, MemoryError> {
    let values = collection::reserve_buffers(heap, super::layout(heap, handle)?.value, capacity.0)?;
    let buffers = Buffers {
        scalars: values.0,
        references: values.1,
        keys: allocate_buffer(heap, u64::from(capacity.0))?,
        hashes: allocate_buffer(heap, u64::from(capacity.0))?,
        occupied: allocate_buffer(heap, u64::from(capacity.0))?,
        index: allocate_buffer(heap, u64::from(capacity.1))?,
    };
    bulk::fill_words(
        heap,
        buffers.index,
        (0, capacity.1),
        u64::from(DICTIONARY_EMPTY_INDEX),
    )?;
    Ok(buffers)
}

fn rebuild(
    heap: &mut Heap,
    handle: Handle,
    capacity: (u32, u32),
    excluded: Option<u32>,
) -> Result<(), MemoryError> {
    let buffers = allocate(heap, handle, capacity)?;
    let used = number(heap, handle, DICTIONARY_USED_OFFSET)?;
    let mut destination = 0_u32;
    for source in 0..used {
        if Some(source) == excluded
            || read_word(
                heap,
                buffer(heap, handle, DICTIONARY_OCCUPIED_OFFSET)?,
                u64::from(source),
            )? == 0
        {
            continue;
        }
        copy_entry(heap, handle, (source, destination), (&buffers, capacity.1))?;
        destination = destination.checked_add(1).ok_or(MemoryError::Internal)?;
    }
    commit(heap, handle, (capacity, destination), buffers)
}

fn copy_entry(
    heap: &mut Heap,
    handle: Handle,
    positions: (u32, u32),
    target: (&Buffers, u32),
) -> Result<(), MemoryError> {
    let (source, destination) = positions;
    let (buffers, index_capacity) = target;
    let layout = super::layout(heap, handle)?.value;
    let source_scalars = buffer(heap, handle, COLLECTION_SCALARS_OFFSET)?;
    let source_references = buffer(heap, handle, COLLECTION_REFERENCES_OFFSET)?;
    bulk::copy_elements(
        heap,
        (source_scalars, source),
        (buffers.scalars, destination),
        (1, layout.scalar_words),
    )?;
    bulk::copy_elements(
        heap,
        (source_references, source),
        (buffers.references, destination),
        (1, layout.reference_words),
    )?;
    let key = read_word(
        heap,
        buffer(heap, handle, DICTIONARY_KEYS_OFFSET)?,
        u64::from(source),
    )?;
    let hash = read_word(
        heap,
        buffer(heap, handle, DICTIONARY_HASHES_OFFSET)?,
        u64::from(source),
    )?;
    write_word(heap, buffers.keys, u64::from(destination), key)?;
    write_word(heap, buffers.hashes, u64::from(destination), hash)?;
    write_word(heap, buffers.occupied, u64::from(destination), 1)?;
    super::index::insert_into(heap, buffers.index, index_capacity, (destination, hash))
}

fn commit(
    heap: &mut Heap,
    handle: Handle,
    target: ((u32, u32), u32),
    buffers: Buffers,
) -> Result<(), MemoryError> {
    for (offset, fresh) in [
        (COLLECTION_SCALARS_OFFSET, buffers.scalars),
        (COLLECTION_REFERENCES_OFFSET, buffers.references),
        (DICTIONARY_KEYS_OFFSET, buffers.keys),
        (DICTIONARY_HASHES_OFFSET, buffers.hashes),
        (DICTIONARY_OCCUPIED_OFFSET, buffers.occupied),
        (DICTIONARY_INDEX_OFFSET, buffers.index),
    ] {
        let replaced = buffer(heap, handle, offset)?;
        heap.store(handle, offset, u64::from(fresh.0))?;
        heap.discard_auxiliary(replaced)?;
    }
    heap.store(handle, COLLECTION_CAPACITY_OFFSET, u64::from(target.0.0))?;
    heap.store(
        handle,
        DICTIONARY_INDEX_CAPACITY_OFFSET,
        u64::from(target.0.1),
    )?;
    heap.store(handle, DICTIONARY_USED_OFFSET, u64::from(target.1))
}
