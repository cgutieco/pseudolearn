use super::{buffer, bulk, collection_layout, collection_length, reserve_buffers};
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::vector_layout::{
    COLLECTION_CAPACITY_OFFSET, COLLECTION_LENGTH_OFFSET, COLLECTION_REFERENCES_OFFSET,
    COLLECTION_SCALARS_OFFSET, COLLECTION_SORTING_FLAG, COLLECTION_VERSION_OFFSET,
};

pub fn vector_clone(
    heap: &mut Heap,
    original: Handle,
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let layout = collection_layout(heap, original)?;
    let length = collection_length(heap, original)?;
    let mut retained = roots.to_vec();
    retained.push(original);
    let copy = super::new_vector(heap, layout, &retained)?;
    if length == 0 {
        return Ok(copy);
    }
    let total_cells = layout
        .logical_cells(length)
        .ok_or(MemoryError::CollectionLimit)?;
    let extra_cells = total_cells.checked_sub(1).ok_or(MemoryError::Internal)?;
    retained.push(copy);
    heap.prepare(extra_cells, &retained)?;
    let (scalars, references) = reserve_buffers(heap, layout, length)?;
    let source_scalars = buffer(heap, original, COLLECTION_SCALARS_OFFSET)?;
    let source_references = buffer(heap, original, COLLECTION_REFERENCES_OFFSET)?;
    bulk::copy_elements(
        heap,
        (source_scalars, 0),
        (scalars, 0),
        (length, layout.scalar_words),
    )?;
    bulk::copy_elements(
        heap,
        (source_references, 0),
        (references, 0),
        (length, layout.reference_words),
    )?;
    finish_clone(heap, copy, (scalars, references), (length, total_cells))?;
    Ok(copy)
}

fn finish_clone(
    heap: &mut Heap,
    copy: Handle,
    buffers: (Handle, Handle),
    totals: (u32, u64),
) -> Result<(), MemoryError> {
    heap.store(copy, COLLECTION_SCALARS_OFFSET, u64::from(buffers.0.0))?;
    heap.store(copy, COLLECTION_REFERENCES_OFFSET, u64::from(buffers.1.0))?;
    heap.store(copy, COLLECTION_CAPACITY_OFFSET, u64::from(totals.0))?;
    heap.store(copy, COLLECTION_LENGTH_OFFSET, u64::from(totals.0))?;
    heap.store(copy, COLLECTION_VERSION_OFFSET, u64::from(totals.0))?;
    super::cells(heap, copy, totals.1)
}

pub fn vector_commit(heap: &mut Heap, original: Handle, copy: Handle) -> Result<(), MemoryError> {
    let layout = collection_layout(heap, original)?;
    let length = collection_length(heap, original)?;
    if layout != collection_layout(heap, copy)? || length != collection_length(heap, copy)? {
        return Err(MemoryError::Internal);
    }
    let version = super::next_version(heap, original)?;
    let source_scalars = buffer(heap, copy, COLLECTION_SCALARS_OFFSET)?;
    let target_scalars = buffer(heap, original, COLLECTION_SCALARS_OFFSET)?;
    let source_references = buffer(heap, copy, COLLECTION_REFERENCES_OFFSET)?;
    let target_references = buffer(heap, original, COLLECTION_REFERENCES_OFFSET)?;
    bulk::copy_elements(
        heap,
        (source_scalars, 0),
        (target_scalars, 0),
        (length, layout.scalar_words),
    )?;
    bulk::copy_elements(
        heap,
        (source_references, 0),
        (target_references, 0),
        (length, layout.reference_words),
    )?;
    heap.store(original, COLLECTION_VERSION_OFFSET, u64::from(version))?;
    let header = heap.word(original, 0)?;
    heap.store(original, 0, header & !COLLECTION_SORTING_FLAG)
}

pub fn vector_reverse(heap: &mut Heap, original: Handle) -> Result<(), MemoryError> {
    check_sorting(heap, original)?;
    let version = super::next_version(heap, original)?;
    let layout = collection_layout(heap, original)?;
    let length = collection_length(heap, original)?;
    let scalars = buffer(heap, original, COLLECTION_SCALARS_OFFSET)?;
    let references = buffer(heap, original, COLLECTION_REFERENCES_OFFSET)?;
    for index in 0..length / 2 {
        let opposite = length
            .checked_sub(index)
            .and_then(|value| value.checked_sub(1))
            .ok_or(MemoryError::Internal)?;
        bulk::swap_elements(heap, scalars, (index, opposite), layout.scalar_words)?;
        bulk::swap_elements(heap, references, (index, opposite), layout.reference_words)?;
    }
    heap.store(original, COLLECTION_VERSION_OFFSET, u64::from(version))
}

pub fn vector_begin_sort(heap: &mut Heap, handle: Handle) -> Result<(), MemoryError> {
    check_sorting(heap, handle)?;
    let header = heap.word(handle, 0)?;
    heap.store(handle, 0, header | COLLECTION_SORTING_FLAG)
}

pub(crate) fn check_sorting(heap: &Heap, handle: Handle) -> Result<(), MemoryError> {
    if heap.word(handle, 0)? & COLLECTION_SORTING_FLAG != 0 {
        Err(MemoryError::CollectionModified)
    } else {
        Ok(())
    }
}
