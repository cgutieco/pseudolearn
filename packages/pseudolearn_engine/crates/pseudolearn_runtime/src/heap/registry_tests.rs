use super::{BlockRecord, Heap, InlineBlock, RELEASED_CELLS};
use crate::collection::cells as update_cells;
use crate::{
    MemoryError, MemoryOptions, ValueKind, allocation_handle, allocation_ordinal,
    live_allocation_handles, new_array,
};
use pseudolearn_abi::Handle;

const INTERNAL: Result<(), MemoryError> = Err(MemoryError::Internal);

fn real_array(heap: &mut Heap, length: i64, roots: &[Handle]) -> Result<Handle, MemoryError> {
    new_array(heap, ValueKind::Real, &[length], roots)
}

fn three_arrays(heap: &mut Heap) -> Result<[Handle; 3], MemoryError> {
    let first = real_array(heap, 4, &[])?;
    let middle = real_array(heap, 4, &[first])?;
    let last = real_array(heap, 4, &[first, middle])?;
    Ok([first, middle, last])
}

fn record_at(heap: &Heap, position: usize) -> Result<BlockRecord, MemoryError> {
    heap.blocks
        .get(position)
        .copied()
        .ok_or(MemoryError::Internal)
}

fn record(handle: Handle, physical: u32, cells: u64) -> BlockRecord {
    BlockRecord {
        handle,
        physical,
        cells,
    }
}

fn live_handles(heap: &Heap) -> Vec<Handle> {
    heap.live_blocks().map(|block| block.handle).collect()
}

#[test]
fn releasing_and_reallocating_the_middle_block_keeps_record_positions() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [first, middle, last] = three_arrays(&mut heap)?;
    let before = record_at(&heap, 1)?;
    heap.collect(&[first, last])?;
    assert_eq!(heap.blocks.len(), 3);
    assert_eq!(record_at(&heap, 0)?.handle, first);
    assert_eq!(record_at(&heap, 2)?.handle, last);
    let tombstone = record_at(&heap, 1)?;
    assert!(tombstone.is_released());
    assert_eq!(tombstone.handle, middle);
    assert_eq!(tombstone.physical, before.physical);
    let reused = real_array(&mut heap, 4, &[first, last])?;
    assert_eq!(reused, middle);
    assert_eq!(heap.blocks.len(), 3);
    assert_eq!(record_at(&heap, 1)?, before);
    assert_eq!(live_handles(&heap), vec![first, middle, last]);
    Ok(())
}

#[test]
fn live_views_exclude_tombstones() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [first, middle, last] = three_arrays(&mut heap)?;
    assert_eq!(live_allocation_handles(&heap), vec![first, middle, last]);
    heap.collect(&[first, last])?;
    assert_eq!(live_handles(&heap), vec![first, last]);
    assert_eq!(live_allocation_handles(&heap), vec![first, last]);
    Ok(())
}

#[test]
fn allocation_handle_ignores_tombstones() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [first, middle, last] = three_arrays(&mut heap)?;
    let first_ordinal = allocation_ordinal(&heap, first)?;
    let middle_ordinal = allocation_ordinal(&heap, middle)?;
    let shape_word = heap.word(middle, 0)?;
    assert_eq!(allocation_handle(&heap, middle_ordinal), Some(middle));
    heap.collect(&[first, last])?;
    assert_eq!(allocation_handle(&heap, middle_ordinal), None);
    heap.store(middle, 0, shape_word)?;
    assert_eq!(allocation_ordinal(&heap, middle)?, middle_ordinal);
    assert_eq!(allocation_handle(&heap, middle_ordinal), None);
    assert_eq!(allocation_handle(&heap, first_ordinal), Some(first));
    Ok(())
}

#[test]
fn add_block_over_a_live_record_is_internal() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [_, middle, _] = three_arrays(&mut heap)?;
    let existing = record_at(&heap, 1)?;
    let snapshot = heap.blocks.clone();
    let overwrite = record(existing.handle, existing.physical, 1);
    assert_eq!(heap.add_block(overwrite), INTERNAL);
    let gap = record(Handle(middle.0.saturating_add(1)), existing.physical, 1);
    assert_eq!(heap.add_block(gap), INTERNAL);
    assert_eq!(heap.blocks, snapshot);
    Ok(())
}

#[test]
fn add_block_over_a_tombstone_requires_the_same_physical_size() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [first, middle, last] = three_arrays(&mut heap)?;
    heap.collect(&[first, last])?;
    let tombstone = record_at(&heap, 1)?;
    let larger = record(middle, tombstone.physical.saturating_add(1), 1);
    assert_eq!(heap.add_block(larger), INTERNAL);
    let smaller = record(middle, tombstone.physical.saturating_sub(1), 1);
    assert_eq!(heap.add_block(smaller), INTERNAL);
    assert!(record_at(&heap, 1)?.is_released());
    let matching = record(middle, tombstone.physical, 1);
    heap.add_block(matching)?;
    assert_eq!(record_at(&heap, 1)?, matching);
    assert_eq!(heap.blocks.len(), 3);
    Ok(())
}

#[test]
fn add_block_with_released_cells_is_resource() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [first, middle, last] = three_arrays(&mut heap)?;
    heap.collect(&[first, last])?;
    let snapshot = heap.blocks.clone();
    let physical = record_at(&heap, 1)?.physical;
    let over_tombstone = record(middle, physical, RELEASED_CELLS);
    assert_eq!(heap.add_block(over_tombstone), Err(MemoryError::Resource));
    let at_end = record(Handle(last.0.saturating_add(100)), physical, RELEASED_CELLS);
    assert_eq!(heap.add_block(at_end), Err(MemoryError::Resource));
    assert_eq!(heap.blocks, snapshot);
    Ok(())
}

#[test]
fn add_block_on_an_empty_registry_pushes_the_record() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let single = record(Handle(1), 2, 0);
    heap.add_block(single)?;
    assert_eq!(heap.blocks, vec![single]);
    assert_eq!(heap.add_block(single), INTERNAL);
    Ok(())
}

#[test]
fn block_lookup_rejects_tombstones_and_unknown_handles() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [first, middle, last] = three_arrays(&mut heap)?;
    heap.collect(&[first, last])?;
    assert_eq!(heap.block(middle), Err(MemoryError::Internal));
    assert_eq!(heap.block(first)?, record_at(&heap, 0)?);
    assert_eq!(heap.block(last)?, record_at(&heap, 2)?);
    assert_eq!(
        heap.block(Handle(first.0.saturating_add(1))),
        Err(MemoryError::Internal)
    );
    assert_eq!(heap.block(Handle(0)), Err(MemoryError::Internal));
    Ok(())
}

#[test]
fn release_record_marks_a_tombstone_and_zeroes_the_shape_word() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [_, middle, _] = three_arrays(&mut heap)?;
    let record = record_at(&heap, 1)?;
    let identity = heap.word(middle, 1)?;
    let (physical, address) = heap.release_record(1)?;
    assert_eq!(u32::try_from(physical).ok(), Some(record.physical));
    assert_eq!(u32::try_from(address).ok(), Some(middle.0));
    assert_eq!(heap.word(middle, 0)?, 0);
    assert_eq!(heap.word(middle, 1)?, identity);
    assert_eq!(record_at(&heap, 1)?.cells, RELEASED_CELLS);
    assert_eq!(heap.release_record(1), Err(MemoryError::Internal));
    assert_eq!(heap.release_record(3), Err(MemoryError::Internal));
    assert_eq!(heap.release_record(usize::MAX), Err(MemoryError::Internal));
    Ok(())
}

#[test]
fn releasing_the_first_and_last_records_keeps_positions() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [first, middle, last] = three_arrays(&mut heap)?;
    heap.collect(&[middle])?;
    assert_eq!(heap.blocks.len(), 3);
    assert!(record_at(&heap, 0)?.is_released());
    assert!(record_at(&heap, 2)?.is_released());
    assert_eq!(live_handles(&heap), vec![middle]);
    let lowest = real_array(&mut heap, 4, &[middle])?;
    assert_eq!(lowest, first);
    let highest = real_array(&mut heap, 4, &[first, middle])?;
    assert_eq!(highest, last);
    assert_eq!(heap.blocks.len(), 3);
    assert_eq!(live_handles(&heap), vec![first, middle, last]);
    Ok(())
}

#[test]
fn registry_made_only_of_tombstones_exposes_nothing_live() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let handles = three_arrays(&mut heap)?;
    let ordinals = handles
        .iter()
        .map(|handle| allocation_ordinal(&heap, *handle))
        .collect::<Result<Vec<_>, _>>()?;
    heap.collect(&[])?;
    assert_eq!(heap.blocks.len(), 3);
    assert!(heap.blocks.iter().all(BlockRecord::is_released));
    assert!(live_handles(&heap).is_empty());
    assert!(live_allocation_handles(&heap).is_empty());
    for (handle, ordinal) in handles.iter().zip(ordinals) {
        assert_eq!(heap.block(*handle), Err(MemoryError::Internal));
        assert_eq!(allocation_handle(&heap, ordinal), None);
    }
    let fresh = real_array(&mut heap, 9, &[])?;
    assert_eq!(heap.blocks.len(), 4);
    assert_eq!(record_at(&heap, 3)?.handle, fresh);
    assert_eq!(live_handles(&heap), vec![fresh]);
    Ok(())
}

#[test]
fn inline_adoption_after_tombstones_pushes_at_the_end() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [first, _, last] = three_arrays(&mut heap)?;
    heap.collect(&[first, last])?;
    let window = heap.inline_window()?;
    let handle = Handle(u32::try_from(window.used).map_err(|_| MemoryError::Internal)?);
    let block = InlineBlock {
        handle,
        physical: 4,
        cells: 3,
    };
    let used = window.used.checked_add(4).ok_or(MemoryError::Internal)?;
    let ordinal = window.ordinal.checked_add(1).ok_or(MemoryError::Internal)?;
    heap.adopt_inline((used, ordinal), &[block])?;
    assert_eq!(heap.blocks.len(), 4);
    assert!(record_at(&heap, 1)?.is_released());
    let adopted = record_at(&heap, 3)?;
    assert_eq!(
        (adopted.handle, adopted.physical, adopted.cells),
        (handle, 4, 3)
    );
    assert_eq!(live_handles(&heap), vec![first, last, handle]);
    Ok(())
}

#[test]
fn inline_adoption_over_a_tombstone_of_another_size_is_internal() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [first, middle, last] = three_arrays(&mut heap)?;
    heap.collect(&[first, last])?;
    let window = heap.inline_window()?;
    let tombstone = record_at(&heap, 1)?;
    let block = InlineBlock {
        handle: middle,
        physical: tombstone.physical.saturating_add(1),
        cells: 1,
    };
    assert_eq!(
        heap.adopt_inline((window.used, window.ordinal), &[block]),
        Err(MemoryError::Internal)
    );
    assert!(record_at(&heap, 1)?.is_released());
    Ok(())
}

#[test]
fn collection_cells_update_rejects_tombstones_and_released_marker() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let [first, middle, last] = three_arrays(&mut heap)?;
    heap.collect(&[first, last])?;
    assert_eq!(update_cells(&mut heap, middle, 10), INTERNAL);
    assert_eq!(update_cells(&mut heap, first, RELEASED_CELLS), INTERNAL);
    assert_eq!(
        update_cells(&mut heap, Handle(first.0.saturating_add(1)), 10),
        INTERNAL
    );
    assert!(record_at(&heap, 1)?.is_released());
    let allocated = heap.allocated_cells;
    let previous = record_at(&heap, 0)?.cells;
    let next = previous.checked_add(4).ok_or(MemoryError::Internal)?;
    update_cells(&mut heap, first, next)?;
    assert_eq!(record_at(&heap, 0)?.cells, next);
    assert_eq!(heap.allocated_cells, allocated.saturating_add(4));
    Ok(())
}
