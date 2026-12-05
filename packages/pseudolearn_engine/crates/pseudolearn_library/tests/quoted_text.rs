use pseudolearn_runtime::{Heap, MemoryOptions, new_text, text_content};

#[test]
fn quoting_preserves_unicode_and_escapes_delimiters() -> Result<(), pseudolearn_runtime::MemoryError>
{
    let mut heap = Heap::new(MemoryOptions::default());
    let original = new_text(&mut heap, "á\n\"\\", false, &[])?;
    let quoted = pseudolearn_library::quote_text(&mut heap, original, &[])?;
    assert_eq!(text_content(&heap, quoted)?, "\"á\\n\\\"\\\\\"");
    Ok(())
}

#[test]
fn quoting_an_absent_reference_is_an_error() {
    let mut heap = Heap::new(MemoryOptions::default());
    assert!(
        pseudolearn_library::quote_text(&mut heap, pseudolearn_runtime::Handle(0), &[]).is_err()
    );
}

fn quote_within_bound(original: &str) -> Result<(), pseudolearn_runtime::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let handle = new_text(&mut heap, original, false, &[])?;
    let bound = pseudolearn_library::quote_cells_bound(&heap, handle)?;
    let before = pseudolearn_runtime::heap_allocated_cells(&heap);
    let quoted = pseudolearn_library::quote_text(&mut heap, handle, &[])?;
    let growth = pseudolearn_runtime::heap_allocated_cells(&heap).saturating_sub(before);
    let needed = pseudolearn_runtime::text_cells(pseudolearn_runtime::text_length(&heap, quoted)?)?;
    assert_eq!(growth, needed, "{original:?}");
    assert!(needed <= bound, "{original:?}");
    Ok(())
}

#[test]
fn quote_bound_follows_ten_cells_per_point_plus_delimiters()
-> Result<(), pseudolearn_runtime::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    for original in ["", "a", "abcdefgh", "😀x", "\u{1b}\u{7f}"] {
        let handle = new_text(&mut heap, original, false, &[])?;
        let points = u64::try_from(original.chars().count())
            .map_err(|_| pseudolearn_runtime::MemoryError::Internal)?;
        let expected = pseudolearn_runtime::text_cells(
            points
                .checked_mul(10)
                .and_then(|scaled| scaled.checked_add(2))
                .ok_or(pseudolearn_runtime::MemoryError::Internal)?,
        )?;
        assert_eq!(
            pseudolearn_library::quote_cells_bound(&heap, handle)?,
            expected
        );
    }
    Ok(())
}

#[test]
fn quoting_ascii_text_stays_within_the_bound() -> Result<(), pseudolearn_runtime::MemoryError> {
    quote_within_bound("plain ascii words")
}

#[test]
fn quoting_delimiters_stays_within_the_bound() -> Result<(), pseudolearn_runtime::MemoryError> {
    quote_within_bound("\"\\\"\\\n\r\t")
}

#[test]
fn quoting_unicode_escaped_controls_stays_within_the_bound()
-> Result<(), pseudolearn_runtime::MemoryError> {
    quote_within_bound("\u{0}\u{1b}\u{7f}\u{9f}")
}

#[test]
fn quoting_a_four_byte_emoji_stays_within_the_bound() -> Result<(), pseudolearn_runtime::MemoryError>
{
    quote_within_bound("😀")
}

#[test]
fn quoting_empty_text_stays_within_the_bound() -> Result<(), pseudolearn_runtime::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let empty = new_text(&mut heap, "", false, &[])?;
    let quoted = pseudolearn_library::quote_text(&mut heap, empty, &[])?;
    assert_eq!(text_content(&heap, quoted)?, "\"\"");
    quote_within_bound("")
}

#[test]
fn quoting_controls_escapes_them_as_unicode_sequences()
-> Result<(), pseudolearn_runtime::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let original = new_text(&mut heap, "\u{1b}\u{9f}", false, &[])?;
    let quoted = pseudolearn_library::quote_text(&mut heap, original, &[])?;
    assert_eq!(text_content(&heap, quoted)?, "\"\\u{1b}\\u{9f}\"");
    Ok(())
}

#[test]
fn quote_bound_of_an_absent_reference_is_uninitialized() {
    let heap = Heap::new(MemoryOptions::default());
    assert_eq!(
        pseudolearn_library::quote_cells_bound(&heap, pseudolearn_runtime::Handle(0)),
        Err(pseudolearn_runtime::MemoryError::Uninitialized)
    );
}
