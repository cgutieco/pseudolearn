use super::{AllocationRequest, Heap, Shape};
use crate::{CollectionPolicy, MemoryError, MemoryOptions, ValueKind};
use pseudolearn_abi::{COMMON_HEADER_WORDS, Handle, array_elements_start_offset};

fn array_request(element: ValueKind, rank: u32, elements: usize) -> AllocationRequest {
    let dimensions = (0..rank)
        .map(|axis| if axis == 0 { elements } else { 1 })
        .map(|extent| u64::try_from(extent).unwrap_or(u64::MAX))
        .collect();
    AllocationRequest {
        shape: Shape::Array {
            element,
            dimensions,
        },
        payload: array_elements_start_offset(rank),
        elements,
        auxiliary: 0,
        cells: u64::try_from(elements)
            .unwrap_or(u64::MAX)
            .saturating_add(1),
        literal: false,
    }
}

fn auxiliary_request(payload: usize, elements: usize) -> AllocationRequest {
    AllocationRequest {
        shape: Shape::Auxiliary,
        payload,
        elements,
        auxiliary: 0,
        cells: 0,
        literal: false,
    }
}

fn block_words(heap: &Heap, handle: Handle) -> Result<Vec<u64>, MemoryError> {
    let record = heap.block(handle)?;
    let start = usize::try_from(handle.0).map_err(|_| MemoryError::Internal)?;
    let physical = usize::try_from(record.physical).map_err(|_| MemoryError::Internal)?;
    let end = start.checked_add(physical).ok_or(MemoryError::Internal)?;
    heap.words
        .get(start..end)
        .map(<[u64]>::to_vec)
        .ok_or(MemoryError::Internal)
}

fn assert_initialized(
    heap: &Heap,
    handle: Handle,
    payload: usize,
    absent: u64,
) -> Result<(), MemoryError> {
    let words = block_words(heap, handle)?;
    let header_payload = words.get(COMMON_HEADER_WORDS..payload).unwrap_or(&[]);
    assert!(header_payload.iter().all(|word| *word == 0));
    let elements = words.get(payload..).ok_or(MemoryError::Internal)?;
    assert!(elements.iter().all(|word| *word == absent));
    Ok(())
}

fn dirty(heap: &mut Heap, handle: Handle) -> Result<(), MemoryError> {
    let physical =
        usize::try_from(heap.block(handle)?.physical).map_err(|_| MemoryError::Internal)?;
    for offset in COMMON_HEADER_WORDS..physical {
        heap.store(handle, offset, 0xDEAD_BEEF)?;
    }
    Ok(())
}

#[test]
fn fresh_arrays_hold_zero_payload_and_absent_elements() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    for element in [
        ValueKind::Integer,
        ValueKind::Real,
        ValueKind::Reference,
        ValueKind::Boolean,
        ValueKind::Character,
    ] {
        let request = array_request(element, 3, 5);
        let payload = request.payload;
        let handle = heap.allocate(request, &[])?;
        assert_initialized(&heap, handle, payload, element.absent())?;
        assert_eq!(heap.array_element_kind(handle)?, element);
        assert_eq!(heap.array_rank(handle)?, 3);
        assert_eq!(block_words(&heap, handle)?.len(), payload.saturating_add(5));
    }
    Ok(())
}

#[test]
fn reused_dirty_addresses_are_fully_reinitialized() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    for (previous, next) in [
        (ValueKind::Real, ValueKind::Real),
        (ValueKind::Real, ValueKind::Integer),
        (ValueKind::Integer, ValueKind::Character),
        (ValueKind::Boolean, ValueKind::Reference),
    ] {
        let original = heap.allocate(array_request(previous, 2, 4), &[])?;
        dirty(&mut heap, original)?;
        heap.collect(&[])?;
        let request = array_request(next, 2, 4);
        let payload = request.payload;
        let reused = heap.allocate(request, &[])?;
        assert_eq!(reused, original);
        assert_initialized(&heap, reused, payload, next.absent())?;
        assert_eq!(heap.array_element_kind(reused)?, next);
        heap.collect(&[])?;
    }
    Ok(())
}

#[test]
fn initialization_does_not_touch_the_neighbouring_block() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let lower = heap.allocate(array_request(ValueKind::Real, 1, 3), &[])?;
    let upper = heap.allocate(array_request(ValueKind::Real, 1, 3), &[lower])?;
    dirty(&mut heap, upper)?;
    let before = block_words(&heap, upper)?;
    heap.collect(&[upper])?;
    let reused = heap.allocate(array_request(ValueKind::Integer, 1, 3), &[upper])?;
    assert_eq!(reused, lower);
    assert_eq!(block_words(&heap, upper)?, before);
    Ok(())
}

#[test]
fn auxiliary_block_without_payload_fills_every_non_header_word() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let original = heap.allocate(auxiliary_request(0, 5), &[])?;
    dirty(&mut heap, original)?;
    heap.collect(&[])?;
    let reused = heap.allocate(auxiliary_request(0, 5), &[])?;
    assert_eq!(reused, original);
    let words = block_words(&heap, reused)?;
    assert_eq!(words.len(), 5);
    assert_eq!(heap.header(reused)?.shape_tag, u32::MAX);
    assert_eq!(heap.word(reused, 1)?, 0);
    assert!(
        words
            .iter()
            .skip(COMMON_HEADER_WORDS)
            .all(|word| *word == 0)
    );
    Ok(())
}

#[test]
fn header_only_block_is_reinitialized_without_elements() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let original = heap.allocate(auxiliary_request(COMMON_HEADER_WORDS, 0), &[])?;
    heap.store(original, 1, 0xDEAD_BEEF)?;
    heap.collect(&[])?;
    let reused = heap.allocate(auxiliary_request(COMMON_HEADER_WORDS, 0), &[])?;
    assert_eq!(reused, original);
    assert_eq!(block_words(&heap, reused)?.len(), COMMON_HEADER_WORDS);
    assert_eq!(heap.header(reused)?.shape_tag, u32::MAX);
    assert_eq!(heap.word(reused, 1)?, 0);
    Ok(())
}

#[test]
fn blocks_smaller_than_the_common_header_are_rejected() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let snapshot = heap.clone();
    assert_eq!(
        heap.allocate(auxiliary_request(0, 1), &[]),
        Err(MemoryError::Internal)
    );
    assert_eq!(
        heap.allocate(auxiliary_request(0, 0), &[]),
        Err(MemoryError::Internal)
    );
    assert_eq!(heap.blocks, snapshot.blocks);
    assert_eq!(heap.used, snapshot.used);
    Ok(())
}

fn disabled_heap(cells: u64) -> Heap {
    Heap::new(MemoryOptions {
        cells,
        collection: CollectionPolicy::Disabled,
        collection_minimum: 1,
    })
}

#[test]
fn disabled_policy_fails_at_the_first_allocation_over_the_budget() -> Result<(), MemoryError> {
    let mut heap = disabled_heap(100);
    let mut roots = Vec::new();
    let mut committed = 0_u64;
    loop {
        let request = array_request(ValueKind::Real, 1, 6);
        let cells = request.cells;
        let outcome = heap.allocate(request, &roots);
        committed = committed.checked_add(cells).ok_or(MemoryError::Internal)?;
        if committed > 100 {
            assert_eq!(outcome, Err(MemoryError::CellLimit));
            break;
        }
        roots.push(outcome?);
    }
    assert_eq!(roots.len(), 14);
    assert_eq!(heap.blocks.len(), 14);
    Ok(())
}

#[test]
fn disabled_policy_accepts_a_bound_equal_to_the_budget() -> Result<(), MemoryError> {
    let mut heap = disabled_heap(10);
    let first = heap.allocate(array_request(ValueKind::Real, 1, 4), &[])?;
    let second = heap.allocate(array_request(ValueKind::Real, 1, 4), &[first])?;
    assert_eq!(heap.allocated_cells, 10);
    assert_eq!(
        heap.allocate(array_request(ValueKind::Real, 1, 0), &[first, second]),
        Err(MemoryError::CellLimit)
    );
    let third = heap.allocate(array_request(ValueKind::Real, 1, 0), &[first])?;
    assert_eq!(heap.live_blocks().count(), 3);
    assert!(heap.block(third).is_ok());
    assert_eq!(heap.allocated_cells, 11);
    Ok(())
}

fn unbounded_heap() -> Heap {
    Heap::new(MemoryOptions {
        cells: u64::MAX,
        ..MemoryOptions::default()
    })
}

#[test]
fn an_overflowing_allocation_counter_collects_instead_of_failing() -> Result<(), MemoryError> {
    let mut heap = unbounded_heap();
    heap.allocated_cells = u64::MAX.saturating_sub(1);
    let kept = heap.allocate(array_request(ValueKind::Real, 1, 4), &[])?;
    assert!(heap.block(kept).is_ok());
    assert_eq!(heap.allocated_cells, 5);
    Ok(())
}

#[test]
fn live_cells_plus_a_request_beyond_u64_is_a_cell_limit() -> Result<(), MemoryError> {
    let mut heap = unbounded_heap();
    let first = heap.allocate(array_request(ValueKind::Real, 1, 4), &[])?;
    let mut request = array_request(ValueKind::Real, 1, 0);
    request.cells = u64::MAX;
    assert_eq!(
        heap.allocate(request, &[first]),
        Err(MemoryError::CellLimit)
    );
    Ok(())
}

#[cfg(feature = "telemetry")]
#[test]
fn disabled_policy_within_budget_never_walks() -> Result<(), MemoryError> {
    let mut heap = disabled_heap(1 << 20);
    let mut roots = Vec::new();
    for _ in 0..200 {
        roots.push(heap.allocate(array_request(ValueKind::Real, 1, 8), &roots)?);
    }
    assert_eq!(heap.statistics().reachability_walks, 0);
    assert_eq!(heap.statistics().collections, 0);
    assert_eq!(heap.statistics().allocations, 200);
    Ok(())
}

#[cfg(feature = "telemetry")]
#[test]
fn disabled_policy_walks_only_once_the_budget_is_exceeded() -> Result<(), MemoryError> {
    let mut heap = disabled_heap(10);
    let first = heap.allocate(array_request(ValueKind::Real, 1, 4), &[])?;
    heap.allocate(array_request(ValueKind::Real, 1, 4), &[first])?;
    assert_eq!(heap.statistics().reachability_walks, 0);
    heap.allocate(array_request(ValueKind::Real, 1, 0), &[])?;
    assert_eq!(heap.statistics().reachability_walks, 1);
    assert_eq!(heap.statistics().collections, 0);
    Ok(())
}

#[cfg(feature = "telemetry")]
#[test]
fn automatic_policy_still_walks_past_the_threshold() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions {
        cells: 1 << 20,
        collection: CollectionPolicy::Automatic,
        collection_minimum: 1,
    });
    let first = heap.allocate(array_request(ValueKind::Real, 1, 8), &[])?;
    heap.allocate(array_request(ValueKind::Real, 1, 8), &[first])?;
    assert_eq!(heap.statistics().reachability_walks, 1);
    Ok(())
}
