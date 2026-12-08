use crate::collection::{
    self, CollectionWords, bulk, collection_layout, collection_length, read_value, write_value,
};
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::vector_layout::{
    COLLECTION_CAPACITY_OFFSET, COLLECTION_LENGTH_OFFSET, COLLECTION_REFERENCES_OFFSET,
    COLLECTION_SCALARS_OFFSET, COLLECTION_VERSION_OFFSET,
};

pub fn vector_get(heap: &Heap, handle: Handle, index: i64) -> Result<CollectionWords, MemoryError> {
    let index = position(heap, handle, index, false)?;
    read_value(heap, handle, index)
}

pub fn vector_set(
    heap: &mut Heap,
    handle: Handle,
    target: (i64, CollectionWords),
) -> Result<(), MemoryError> {
    crate::collection::reorder::check_sorting(heap, handle)?;
    let index = position(heap, handle, target.0, false)?;
    write_value(heap, handle, index, &target.1)
}

pub fn vector_set_words(
    heap: &mut Heap,
    handle: Handle,
    index: i64,
    payload: (&[u64], &[u64]),
) -> Result<(), MemoryError> {
    crate::collection::reorder::check_sorting(heap, handle)?;
    let index = position(heap, handle, index, false)?;
    collection::write_word_slices(heap, handle, index, payload)
}

pub fn vector_insert(
    heap: &mut Heap,
    handle: Handle,
    target: (i64, CollectionWords),
    roots: &[Handle],
) -> Result<(), MemoryError> {
    let references: Vec<u64> = target
        .1
        .references
        .iter()
        .map(|reference| u64::from(reference.0))
        .collect();
    vector_insert_words(
        heap,
        handle,
        (target.0, (&target.1.scalars, &references)),
        roots,
    )
}

pub fn vector_insert_words(
    heap: &mut Heap,
    handle: Handle,
    target: (i64, (&[u64], &[u64])),
    roots: &[Handle],
) -> Result<(), MemoryError> {
    crate::collection::reorder::check_sorting(heap, handle)?;
    let index = position(heap, handle, target.0, true)?;
    let length = collection_length(heap, handle)?;
    let next = length.checked_add(1).ok_or(MemoryError::CollectionLimit)?;
    let layout = collection_layout(heap, handle)?;
    collection::slices_match(layout, target.1.0, target.1.1)?;
    let version = collection::next_version(heap, handle)?;
    let cells = layout
        .logical_cells(next)
        .ok_or(MemoryError::CollectionLimit)?;
    let delta = cells
        .checked_sub(layout.logical_cells(length).ok_or(MemoryError::Internal)?)
        .ok_or(MemoryError::Internal)?;
    if heap.needs_collection(delta) {
        let retained = collection::retained_words(roots, handle, target.1.1)?;
        heap.prepare(delta, &retained)?;
    }
    grow(heap, handle, next)?;
    shift_right(heap, handle, (index, length), layout)?;
    collection::write_word_slices(heap, handle, index, target.1)?;
    heap.store(handle, COLLECTION_LENGTH_OFFSET, u64::from(next))?;
    heap.store(handle, COLLECTION_VERSION_OFFSET, u64::from(version))?;
    collection::cells(heap, handle, cells)
}

pub fn vector_remove(heap: &mut Heap, handle: Handle, index: i64) -> Result<(), MemoryError> {
    crate::collection::reorder::check_sorting(heap, handle)?;
    let index = position(heap, handle, index, false)?;
    let length = collection_length(heap, handle)?;
    let version = collection::next_version(heap, handle)?;
    let layout = collection_layout(heap, handle)?;
    shift_left(heap, handle, (index, length), layout)?;
    let next = length.checked_sub(1).ok_or(MemoryError::Internal)?;
    collection::clear_value(heap, handle, next)?;
    heap.store(handle, COLLECTION_LENGTH_OFFSET, u64::from(next))?;
    heap.store(handle, COLLECTION_VERSION_OFFSET, u64::from(version))?;
    let cells = layout.logical_cells(next).ok_or(MemoryError::Internal)?;
    collection::cells(heap, handle, cells)
}

fn shift_right(
    heap: &mut Heap,
    handle: Handle,
    bounds: (u32, u32),
    layout: pseudolearn_abi::VectorLayout,
) -> Result<(), MemoryError> {
    let count = bounds.1.saturating_sub(bounds.0);
    if count == 0 {
        return Ok(());
    }
    let destination = bounds.0.checked_add(1).ok_or(MemoryError::Internal)?;
    let scalars = collection::buffer(heap, handle, COLLECTION_SCALARS_OFFSET)?;
    let references = collection::buffer(heap, handle, COLLECTION_REFERENCES_OFFSET)?;
    bulk::copy_elements(
        heap,
        (scalars, bounds.0),
        (scalars, destination),
        (count, layout.scalar_words),
    )?;
    bulk::copy_elements(
        heap,
        (references, bounds.0),
        (references, destination),
        (count, layout.reference_words),
    )
}

fn shift_left(
    heap: &mut Heap,
    handle: Handle,
    bounds: (u32, u32),
    layout: pseudolearn_abi::VectorLayout,
) -> Result<(), MemoryError> {
    let source = bounds.0.checked_add(1).ok_or(MemoryError::Internal)?;
    let count = bounds.1.saturating_sub(source);
    if count == 0 {
        return Ok(());
    }
    let scalars = collection::buffer(heap, handle, COLLECTION_SCALARS_OFFSET)?;
    let references = collection::buffer(heap, handle, COLLECTION_REFERENCES_OFFSET)?;
    bulk::copy_elements(
        heap,
        (scalars, source),
        (scalars, bounds.0),
        (count, layout.scalar_words),
    )?;
    bulk::copy_elements(
        heap,
        (references, source),
        (references, bounds.0),
        (count, layout.reference_words),
    )
}

fn position(heap: &Heap, handle: Handle, index: i64, insertion: bool) -> Result<u32, MemoryError> {
    let index = u32::try_from(index).map_err(|_| MemoryError::IndexOutOfRange)?;
    let length = collection_length(heap, handle)?;
    if index > length || (!insertion && index == length) {
        return Err(MemoryError::IndexOutOfRange);
    }
    Ok(index)
}

fn grow(heap: &mut Heap, handle: Handle, needed: u32) -> Result<(), MemoryError> {
    let current = collection::capacity(heap, handle)?;
    let layout = collection_layout(heap, handle)?;
    collection::limit(
        heap,
        needed,
        layout
            .storage_words(needed)
            .ok_or(MemoryError::CollectionLimit)?,
    )?;
    if needed <= current {
        return Ok(());
    }
    let capacity = next_capacity(heap, layout, current)?;
    let buffers = collection::reserve_buffers(heap, layout, capacity)?;
    let length = collection_length(heap, handle)?;
    let old_scalars = collection::buffer(heap, handle, COLLECTION_SCALARS_OFFSET)?;
    let old_references = collection::buffer(heap, handle, COLLECTION_REFERENCES_OFFSET)?;
    bulk::copy_elements(
        heap,
        (old_scalars, 0),
        (buffers.0, 0),
        (length, layout.scalar_words),
    )?;
    bulk::copy_elements(
        heap,
        (old_references, 0),
        (buffers.1, 0),
        (length, layout.reference_words),
    )?;
    for (offset, fresh) in [
        (COLLECTION_SCALARS_OFFSET, buffers.0),
        (COLLECTION_REFERENCES_OFFSET, buffers.1),
    ] {
        let replaced = collection::buffer(heap, handle, offset)?;
        heap.store(handle, offset, u64::from(fresh.0))?;
        heap.discard_auxiliary(replaced)?;
    }
    heap.store(handle, COLLECTION_CAPACITY_OFFSET, u64::from(capacity))
}

fn next_capacity(
    heap: &Heap,
    layout: pseudolearn_abi::VectorLayout,
    current: u32,
) -> Result<u32, MemoryError> {
    let width = u64::from(
        layout
            .element_words()
            .ok_or(MemoryError::CollectionLimit)?
            .max(1),
    );
    let maximum = heap.options.cells.min(u64::from(u32::MAX - 2)).min(
        heap.options
            .cells
            .min(u64::from(u32::MAX))
            .checked_div(width)
            .ok_or(MemoryError::CollectionLimit)?,
    );
    let doubled = u64::from(current.max(1))
        .checked_mul(if current == 0 { 1 } else { 2 })
        .ok_or(MemoryError::CollectionLimit)?;
    u32::try_from(doubled.min(maximum)).map_err(|_| MemoryError::CollectionLimit)
}

#[cfg(test)]
#[path = "vector_tests.rs"]
mod tests;
