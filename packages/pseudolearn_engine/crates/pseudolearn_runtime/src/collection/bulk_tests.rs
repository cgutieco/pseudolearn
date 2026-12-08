use super::{copy_elements, fill_words, swap_elements};
use crate::collection::storage::{allocate_buffer, read_word, write_word};
use crate::{Handle, Heap, MemoryError, MemoryOptions};

fn filled_buffer(heap: &mut Heap, count: u32) -> Result<Handle, MemoryError> {
    let handle = allocate_buffer(heap, u64::from(count))?;
    for offset in 0..count {
        write_word(
            heap,
            handle,
            u64::from(offset),
            u64::from(offset).saturating_add(10),
        )?;
    }
    Ok(handle)
}

#[test]
fn overlapping_copies_forward_and_backward_preserve_words() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let buffer = filled_buffer(&mut heap, 6)?;
    copy_elements(&mut heap, (buffer, 0), (buffer, 1), (2, 2))?;
    let expected_forward = [10, 11, 10, 11, 12, 13];
    for (offset, expected) in expected_forward.iter().enumerate() {
        assert_eq!(
            read_word(
                &heap,
                buffer,
                u64::try_from(offset).map_err(|_| MemoryError::Internal)?
            )?,
            *expected
        );
    }
    copy_elements(&mut heap, (buffer, 1), (buffer, 0), (2, 2))?;
    let expected_backward = [10, 11, 12, 13, 12, 13];
    for (offset, expected) in expected_backward.iter().enumerate() {
        assert_eq!(
            read_word(
                &heap,
                buffer,
                u64::try_from(offset).map_err(|_| MemoryError::Internal)?
            )?,
            *expected
        );
    }
    Ok(())
}

#[test]
fn zero_count_zero_width_and_out_of_bounds_are_handled() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let source = filled_buffer(&mut heap, 4)?;
    let destination = allocate_buffer(&mut heap, 4)?;
    copy_elements(&mut heap, (source, 0), (destination, 0), (0, 2))?;
    copy_elements(&mut heap, (source, 0), (destination, 0), (2, 0))?;
    assert_eq!(
        copy_elements(&mut heap, (source, 0), (destination, 0), (10, 2)),
        Err(MemoryError::Internal)
    );
    assert_eq!(
        copy_elements(&mut heap, (Handle(0), 0), (destination, 0), (1, 1)),
        Err(MemoryError::Internal)
    );
    Ok(())
}

#[test]
fn swap_and_fill_modify_exact_ranges() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let buffer = filled_buffer(&mut heap, 4)?;
    swap_elements(&mut heap, buffer, (0, 1), 2)?;
    assert_eq!(read_word(&heap, buffer, 0)?, 12);
    assert_eq!(read_word(&heap, buffer, 1)?, 13);
    assert_eq!(read_word(&heap, buffer, 2)?, 10);
    assert_eq!(read_word(&heap, buffer, 3)?, 11);
    fill_words(&mut heap, buffer, (1, 3), 99)?;
    assert_eq!(read_word(&heap, buffer, 0)?, 12);
    assert_eq!(read_word(&heap, buffer, 1)?, 99);
    assert_eq!(read_word(&heap, buffer, 2)?, 99);
    assert_eq!(read_word(&heap, buffer, 3)?, 11);
    Ok(())
}
