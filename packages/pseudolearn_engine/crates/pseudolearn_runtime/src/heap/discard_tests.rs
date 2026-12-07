use super::{AllocationRequest, Heap, Shape};
use crate::{MemoryError, MemoryOptions, ValueKind};
use pseudolearn_abi::Handle;

fn auxiliary(heap: &mut Heap, elements: usize) -> Result<Handle, MemoryError> {
    heap.allocate(
        AllocationRequest {
            shape: Shape::Auxiliary,
            payload: 2,
            elements,
            auxiliary: 0,
            cells: 0,
            literal: false,
        },
        &[],
    )
}

#[test]
fn discarded_buffer_is_reused_by_the_next_allocation_of_its_size() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let first = auxiliary(&mut heap, 6)?;
    let _second = auxiliary(&mut heap, 6)?;
    heap.discard_auxiliary(first)?;
    assert_eq!(heap.block(first), Err(MemoryError::Internal));
    let used = heap.used;
    assert_eq!(
        auxiliary(&mut heap, 7).map(|handle| handle == first),
        Ok(false)
    );
    let reused = auxiliary(&mut heap, 6)?;
    assert_eq!(reused, first);
    assert_eq!(heap.used, used.saturating_add(9));
    assert_eq!(heap.free.mask(), 0);
    Ok(())
}

#[test]
fn discarding_the_absent_handle_does_nothing() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let before = heap.clone();
    heap.discard_auxiliary(Handle(0))?;
    assert_eq!(heap, before);
    Ok(())
}

#[test]
fn discarding_twice_or_a_managed_value_is_an_internal_fault() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let buffer = auxiliary(&mut heap, 1)?;
    heap.discard_auxiliary(buffer)?;
    assert_eq!(heap.discard_auxiliary(buffer), Err(MemoryError::Internal));
    let array = crate::new_array(&mut heap, ValueKind::Integer, &[2], &[])?;
    assert_eq!(heap.discard_auxiliary(array), Err(MemoryError::Internal));
    assert!(heap.block(array).is_ok());
    Ok(())
}

#[test]
fn a_crowded_class_leaves_a_higher_buffer_for_the_collector() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let mut buffers = Vec::new();
    for _ in 0..66 {
        buffers.push(auxiliary(&mut heap, 3)?);
    }
    let (last, crowded) = buffers.split_last().ok_or(MemoryError::Internal)?;
    let (lowest, rest) = crowded.split_first().ok_or(MemoryError::Internal)?;
    for buffer in rest {
        heap.discard_auxiliary(*buffer)?;
    }
    heap.discard_auxiliary(*last)?;
    assert!(heap.block(*last).is_ok());
    heap.discard_auxiliary(*lowest)?;
    assert_eq!(heap.block(*lowest), Err(MemoryError::Internal));
    heap.collect(&[])?;
    assert_eq!(heap.block(*last), Err(MemoryError::Internal));
    assert_eq!(auxiliary(&mut heap, 3)?, *lowest);
    Ok(())
}
