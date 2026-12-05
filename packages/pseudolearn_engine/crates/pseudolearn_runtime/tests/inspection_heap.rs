use pseudolearn_runtime::{Heap, MemoryOptions, ValueKind};

#[test]
fn bounds_a_heap_copy_without_altering_the_original() -> Result<(), pseudolearn_runtime::MemoryError>
{
    let mut original = Heap::new(MemoryOptions::default());
    let array = pseudolearn_runtime::new_array(&mut original, ValueKind::Integer, &[2], &[])?;
    pseudolearn_runtime::write_element(&mut original, array, (&[0], 7))?;
    let mut copied = pseudolearn_runtime::clone_heap_bounded(&original, 3)?;
    pseudolearn_runtime::write_element(&mut copied, array, (&[0], 9))?;
    assert_eq!(
        pseudolearn_runtime::read_element(&original, array, &[0])?,
        7
    );
    assert_eq!(pseudolearn_runtime::read_element(&copied, array, &[0])?, 9);
    assert!(
        pseudolearn_runtime::new_array(&mut copied, ValueKind::Integer, &[1], &[array]).is_err()
    );
    Ok(())
}

#[test]
fn rejects_an_existing_heap_larger_than_the_capture_budget()
-> Result<(), pseudolearn_runtime::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    pseudolearn_runtime::new_array(&mut heap, ValueKind::Integer, &[2], &[])?;
    assert!(pseudolearn_runtime::clone_heap_bounded(&heap, 1).is_err());
    Ok(())
}

fn bounded_copy(
    maximum_cells: u64,
) -> Result<(Heap, pseudolearn_runtime::Handle), pseudolearn_runtime::MemoryError> {
    let mut original = Heap::new(MemoryOptions::default());
    let array = pseudolearn_runtime::new_array(&mut original, ValueKind::Integer, &[2], &[])?;
    pseudolearn_runtime::write_element(&mut original, array, (&[0], 7))?;
    let copied = pseudolearn_runtime::clone_heap_bounded(&original, maximum_cells)?;
    Ok((copied, array))
}

#[test]
fn a_bounded_copy_accepts_many_allocations_within_its_budget()
-> Result<(), pseudolearn_runtime::MemoryError> {
    let (mut copied, array) = bounded_copy(20)?;
    let mut roots = vec![array];
    for _ in 0..17 {
        let handle = pseudolearn_runtime::new_array(&mut copied, ValueKind::Integer, &[0], &roots)?;
        roots.push(handle);
    }
    assert_eq!(copied.reachable_cells(&roots)?, 20);
    assert_eq!(
        pseudolearn_runtime::new_array(&mut copied, ValueKind::Integer, &[0], &roots),
        Err(pseudolearn_runtime::MemoryError::CellLimit)
    );
    assert_eq!(pseudolearn_runtime::read_element(&copied, array, &[0])?, 7);
    Ok(())
}

#[test]
fn a_bounded_copy_never_collects_unreachable_allocations()
-> Result<(), pseudolearn_runtime::MemoryError> {
    let (mut copied, array) = bounded_copy(20)?;
    let mut garbage = Vec::new();
    for _ in 0..100 {
        garbage.push(pseudolearn_runtime::new_array(
            &mut copied,
            ValueKind::Integer,
            &[0],
            &[array],
        )?);
    }
    let live = pseudolearn_runtime::live_allocation_handles(&copied);
    assert!(garbage.iter().all(|handle| live.contains(handle)));
    assert_eq!(pseudolearn_runtime::heap_allocated_cells(&copied), 103);
    assert_eq!(pseudolearn_runtime::read_element(&copied, array, &[0])?, 7);
    Ok(())
}

#[test]
fn a_bounded_copy_fails_exactly_when_reachable_and_requested_cells_exceed_the_bound()
-> Result<(), pseudolearn_runtime::MemoryError> {
    let (mut fitting, array) = bounded_copy(20)?;
    pseudolearn_runtime::new_array(&mut fitting, ValueKind::Integer, &[16], &[array])?;
    let (mut exceeding, array) = bounded_copy(20)?;
    assert_eq!(
        pseudolearn_runtime::new_array(&mut exceeding, ValueKind::Integer, &[17], &[array]),
        Err(pseudolearn_runtime::MemoryError::CellLimit)
    );
    let (mut unrooted, _) = bounded_copy(20)?;
    pseudolearn_runtime::new_array(&mut unrooted, ValueKind::Integer, &[19], &[])?;
    let (mut oversized, _) = bounded_copy(20)?;
    assert_eq!(
        pseudolearn_runtime::new_array(&mut oversized, ValueKind::Integer, &[20], &[]),
        Err(pseudolearn_runtime::MemoryError::CellLimit)
    );
    Ok(())
}

#[test]
fn a_bounded_copy_never_exceeds_the_original_budget() -> Result<(), pseudolearn_runtime::MemoryError>
{
    let mut original = Heap::new(MemoryOptions {
        cells: 6,
        ..MemoryOptions::default()
    });
    let array = pseudolearn_runtime::new_array(&mut original, ValueKind::Integer, &[2], &[])?;
    let mut copied = pseudolearn_runtime::clone_heap_bounded(&original, 1000)?;
    pseudolearn_runtime::new_array(&mut copied, ValueKind::Integer, &[2], &[array])?;
    assert_eq!(
        pseudolearn_runtime::new_array(&mut copied, ValueKind::Integer, &[3], &[array]),
        Err(pseudolearn_runtime::MemoryError::CellLimit)
    );
    Ok(())
}

#[test]
fn a_bound_equal_to_the_committed_cells_is_accepted() -> Result<(), pseudolearn_runtime::MemoryError>
{
    let (mut copied, array) = bounded_copy(3)?;
    assert_eq!(pseudolearn_runtime::read_element(&copied, array, &[0])?, 7);
    assert_eq!(
        pseudolearn_runtime::new_array(&mut copied, ValueKind::Integer, &[0], &[array]),
        Err(pseudolearn_runtime::MemoryError::CellLimit)
    );
    assert!(pseudolearn_runtime::clone_heap_bounded(&copied, 2).is_err());
    assert!(
        pseudolearn_runtime::clone_heap_bounded(&Heap::new(MemoryOptions::default()), 0).is_ok()
    );
    Ok(())
}
