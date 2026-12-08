use super::{
    buffer, collection_check_version, collection_layout, collection_length, collection_version,
    sort_strings, vector_begin_sort, vector_clone, vector_commit,
};
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::NaturalSortKind;
use pseudolearn_abi::vector_layout::{
    COLLECTION_BUFFER_OFFSET, COLLECTION_SCALARS_OFFSET, COLLECTION_VERSION_OFFSET,
};

pub fn vector_sort_natural(
    heap: &mut Heap,
    handle: Handle,
    kind: NaturalSortKind,
    roots: &[Handle],
) -> Result<(), MemoryError> {
    let mut slice = roots;
    vector_sort_natural_with_roots(heap, handle, kind, &mut slice)
}

pub fn vector_sort_natural_with_roots(
    heap: &mut Heap,
    handle: Handle,
    kind: NaturalSortKind,
    roots: &mut dyn crate::RootSource,
) -> Result<(), MemoryError> {
    let layout = collection_layout(heap, handle)?;
    validate_layout(layout, kind)?;
    vector_begin_sort(heap, handle)?;
    let version = collection_version(heap, handle)?;
    let length =
        usize::try_from(collection_length(heap, handle)?).map_err(|_| MemoryError::Internal)?;
    let length_u32 = u32::try_from(length).map_err(|_| MemoryError::CollectionLimit)?;
    let needed = layout
        .logical_cells(length_u32)
        .unwrap_or(u64::MAX)
        .saturating_add(1)
        .saturating_mul(2);
    let mut collected = Vec::new();
    if heap.may_collect_within(needed) {
        roots.collect_roots(&mut collected)?;
    }
    collected.push(handle);
    let source = vector_clone(heap, handle, &collected)?;
    collected.push(source);
    let scratch = vector_clone(heap, handle, &collected)?;
    let (final_sorted, passes) = sort_passes(heap, (source, scratch), length, kind)?;
    let clone_version = collection_version(heap, source)?
        .checked_add(passes)
        .ok_or(MemoryError::CollectionVersion)?;
    heap.store(source, COLLECTION_VERSION_OFFSET, u64::from(clone_version))?;
    collection_check_version(heap, handle, version)?;
    vector_commit(heap, handle, final_sorted)
}

fn sort_passes(
    heap: &mut Heap,
    pair: (Handle, Handle),
    length: usize,
    kind: NaturalSortKind,
) -> Result<(Handle, u32), MemoryError> {
    let mut width = 1_usize;
    let mut current_source = pair.0;
    let mut current_scratch = pair.1;
    let mut passes = 0_u32;
    while width < length {
        if kind == NaturalSortKind::String {
            sort_strings::merge_string_pass(
                heap,
                (current_source, current_scratch),
                (length, width),
            )?;
        } else {
            merge_scalar_pass(
                heap,
                (current_source, current_scratch),
                (length, width),
                kind,
            )?;
        }
        std::mem::swap(&mut current_source, &mut current_scratch);
        passes = passes
            .checked_add(1)
            .ok_or(MemoryError::CollectionVersion)?;
        width = width.checked_mul(2).ok_or(MemoryError::Internal)?;
    }
    Ok((current_source, passes))
}

fn validate_layout(
    layout: pseudolearn_abi::VectorLayout,
    kind: NaturalSortKind,
) -> Result<(), MemoryError> {
    let expected = if kind == NaturalSortKind::String {
        (0, 1)
    } else {
        (1, 0)
    };
    if (layout.scalar_words, layout.reference_words) != expected {
        return Err(MemoryError::Internal);
    }
    Ok(())
}

fn merge_scalar_pass(
    heap: &mut Heap,
    pair: (Handle, Handle),
    dimensions: (usize, usize),
    kind: NaturalSortKind,
) -> Result<(), MemoryError> {
    let (length, width) = dimensions;
    let source_bank = buffer(heap, pair.0, COLLECTION_SCALARS_OFFSET)?;
    let scratch_bank = buffer(heap, pair.1, COLLECTION_SCALARS_OFFSET)?;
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
    let (source_slice, scratch_slice) = disjoint_slices(
        &mut heap.words,
        (source_start, source_end),
        (scratch_start, scratch_end),
    )?;
    merge_runs(source_slice, scratch_slice, width, kind)
}

fn disjoint_slices(
    words: &mut [u64],
    source: (usize, usize),
    scratch: (usize, usize),
) -> Result<(&[u64], &mut [u64]), MemoryError> {
    if source.1 <= scratch.0 {
        let (left, right) = words
            .split_at_mut_checked(scratch.0)
            .ok_or(MemoryError::Internal)?;
        let span = scratch
            .1
            .checked_sub(scratch.0)
            .ok_or(MemoryError::Internal)?;
        return Ok((
            left.get(source.0..source.1).ok_or(MemoryError::Internal)?,
            right.get_mut(..span).ok_or(MemoryError::Internal)?,
        ));
    }
    if scratch.1 <= source.0 {
        let (left, right) = words
            .split_at_mut_checked(source.0)
            .ok_or(MemoryError::Internal)?;
        let span = source
            .1
            .checked_sub(source.0)
            .ok_or(MemoryError::Internal)?;
        return Ok((
            right.get(..span).ok_or(MemoryError::Internal)?,
            left.get_mut(scratch.0..scratch.1)
                .ok_or(MemoryError::Internal)?,
        ));
    }
    Err(MemoryError::Internal)
}

fn merge_runs(
    source: &[u64],
    scratch: &mut [u64],
    width: usize,
    kind: NaturalSortKind,
) -> Result<(), MemoryError> {
    let length = source.len();
    let mut start = 0_usize;
    while start < length {
        let middle = start.saturating_add(width).min(length);
        let end = middle.saturating_add(width).min(length);
        let left_run = source.get(start..middle).ok_or(MemoryError::Internal)?;
        let right_run = source.get(middle..end).ok_or(MemoryError::Internal)?;
        let target = scratch.get_mut(start..end).ok_or(MemoryError::Internal)?;
        merge_slice_run((left_run, right_run), target, kind)?;
        start = end;
    }
    Ok(())
}

fn merge_slice_run(
    runs: (&[u64], &[u64]),
    mut target: &mut [u64],
    kind: NaturalSortKind,
) -> Result<(), MemoryError> {
    let (mut left_run, mut right_run) = runs;
    while let (Some((left_word, left_rest)), Some((right_word, right_rest))) =
        (left_run.split_first(), right_run.split_first())
    {
        let Some((slot, target_rest)) = target.split_first_mut() else {
            return Err(MemoryError::Internal);
        };
        if scalar_less_equal(kind, *left_word, *right_word) {
            *slot = *left_word;
            left_run = left_rest;
        } else {
            *slot = *right_word;
            right_run = right_rest;
        }
        target = target_rest;
    }
    let remainder = if left_run.is_empty() {
        right_run
    } else {
        left_run
    };
    if target.len() != remainder.len() {
        return Err(MemoryError::Internal);
    }
    target.copy_from_slice(remainder);
    Ok(())
}

fn scalar_less_equal(kind: NaturalSortKind, left: u64, right: u64) -> bool {
    match kind {
        NaturalSortKind::Integer => {
            i64::from_ne_bytes(left.to_ne_bytes()) <= i64::from_ne_bytes(right.to_ne_bytes())
        }
        NaturalSortKind::Real => f64::from_bits(left) <= f64::from_bits(right),
        NaturalSortKind::Character | NaturalSortKind::Boolean => left <= right,
        NaturalSortKind::String => false,
    }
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

#[cfg(test)]
#[path = "sort_tests.rs"]
mod tests;
