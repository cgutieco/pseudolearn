use pseudolearn_runtime::{
    Handle, Heap, MemoryError, MemoryOptions, TextPart, arena_length, concat_cells, concat_parts,
    concat_text, heap_allocated_cells, heap_used_words, new_text, text_cells, text_character,
    text_content, text_length,
};

#[test]
fn shared_appends_preserve_prefixes_and_branched_results() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let right = new_text(&mut heap, "🦀", true, &[])?;
    let prefix = new_text(&mut heap, "a", false, &[right])?;
    let first = concat_text(&mut heap, prefix, right, &[prefix, right])?;
    let second = concat_text(&mut heap, prefix, right, &[prefix, right, first])?;
    let doubled = concat_text(&mut heap, first, first, &[prefix, first, second])?;
    assert_eq!(text_content(&heap, prefix), Ok("a"));
    assert_eq!(text_content(&heap, first), Ok("a🦀"));
    assert_eq!(text_content(&heap, second), Ok("a🦀"));
    assert_eq!(text_content(&heap, doubled), Ok("a🦀a🦀"));
    heap.collect(&[prefix, first, second, doubled])?;
    assert_eq!(text_content(&heap, first), Ok("a🦀"));
    assert_eq!(text_content(&heap, doubled), Ok("a🦀a🦀"));
    Ok(())
}

#[test]
fn unicode_breadcrumbs_observe_code_points_without_normalization() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let text = "e\u{301}🦀".repeat(65);
    let handle = new_text(&mut heap, &text, false, &[])?;
    assert_eq!(text_length(&heap, handle), Ok(195));
    for position in [0, 63, 64, 127, 128, 194] {
        let expected = usize::try_from(position)
            .ok()
            .and_then(|index| text.chars().nth(index));
        assert_eq!(text_character(&mut heap, handle, position).ok(), expected);
    }
    assert_eq!(
        text_character(&mut heap, handle, 195),
        Err(MemoryError::StringPositionOutOfRange)
    );
    assert_eq!(
        text_character(&mut heap, handle, -1),
        Err(MemoryError::StringPositionOutOfRange)
    );
    Ok(())
}

#[test]
fn breadcrumb_extension_and_compaction_keep_shared_prefix_indices() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let suffix = new_text(&mut heap, "🦀", true, &[])?;
    let mut current = new_text(&mut heap, &"é".repeat(64), false, &[suffix])?;
    let prefix = current;
    assert_eq!(text_character(&mut heap, prefix, 63), Ok('é'));
    for _ in 0..130 {
        current = concat_text(&mut heap, current, suffix, &[prefix, current, suffix])?;
        let last = i64::try_from(
            text_length(&heap, current)?
                .checked_sub(1)
                .ok_or(MemoryError::Internal)?,
        )
        .map_err(|_| MemoryError::Internal)?;
        assert_eq!(text_character(&mut heap, current, last), Ok('🦀'));
    }
    let before = text_content(&heap, current)?.to_owned();
    heap.collect(&[prefix, current])?;
    assert_eq!(text_content(&heap, current), Ok(before.as_str()));
    assert_eq!(text_character(&mut heap, prefix, 63), Ok('é'));
    assert_eq!(text_character(&mut heap, current, 64), Ok('🦀'));
    assert_eq!(text_character(&mut heap, current, 193), Ok('🦀'));
    Ok(())
}

#[test]
fn an_unreachable_literal_keeps_working_after_its_index_is_released() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let literal = new_text(&mut heap, &"ñ".repeat(130), true, &[])?;
    assert_eq!(text_character(&mut heap, literal, 100), Ok('ñ'));
    heap.collect(&[])?;
    assert_eq!(text_character(&mut heap, literal, 129), Ok('ñ'));
    heap.collect(&[])?;
    assert_eq!(text_length(&heap, literal), Ok(130));
    Ok(())
}

#[test]
fn texts_sharing_a_prefix_share_one_index_released_once() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let base = new_text(&mut heap, &"é".repeat(70), false, &[])?;
    let extended = concat_text(&mut heap, base, base, &[base])?;
    assert_eq!(text_character(&mut heap, base, 65), Ok('é'));
    assert_eq!(text_character(&mut heap, extended, 66), Ok('é'));
    heap.collect(&[base, extended])?;
    assert_eq!(text_character(&mut heap, extended, 139), Ok('é'));
    assert_eq!(text_content(&heap, base).map(str::len), Ok(140));
    Ok(())
}

#[test]
fn a_four_byte_character_joins_either_side_of_a_text() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let base = new_text(&mut heap, "año", false, &[])?;
    let crab = TextPart::Character('🦀');
    let appended = concat_parts(&mut heap, TextPart::Text(base), crab, &[base])?;
    let prepended = concat_parts(&mut heap, crab, TextPart::Text(base), &[base, appended])?;
    let alone = concat_parts(&mut heap, crab, crab, &[base, appended, prepended])?;
    assert_eq!(text_content(&heap, appended), Ok("año🦀"));
    assert_eq!(text_content(&heap, prepended), Ok("🦀año"));
    assert_eq!(text_content(&heap, alone), Ok("🦀🦀"));
    assert_eq!(text_length(&heap, appended), Ok(4));
    assert_eq!(text_length(&heap, prepended), Ok(4));
    assert_eq!(text_character(&mut heap, appended, 3), Ok('🦀'));
    assert_eq!(text_character(&mut heap, prepended, 1), Ok('a'));
    heap.collect(&[appended, prepended, alone])?;
    assert_eq!(text_content(&heap, prepended), Ok("🦀año"));
    assert_eq!(text_content(&heap, alone), Ok("🦀🦀"));
    Ok(())
}

#[test]
fn concatenating_two_empty_texts_yields_an_empty_text() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let left = new_text(&mut heap, "", false, &[])?;
    let right = new_text(&mut heap, "", true, &[left])?;
    let arena_before = arena_length(&heap);
    let joined = concat_text(&mut heap, left, right, &[left, right])?;
    assert_eq!(text_content(&heap, joined), Ok(""));
    assert_eq!(text_length(&heap, joined), Ok(0));
    assert_eq!(arena_length(&heap), arena_before);
    assert_eq!(
        concat_cells(&heap, TextPart::Text(left), TextPart::Text(right)),
        Ok(1)
    );
    Ok(())
}

#[test]
fn a_left_text_at_the_arena_end_is_extended_in_place() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let left = new_text(&mut heap, "ñu", false, &[])?;
    let right = TextPart::Character('é');
    let arena_before = arena_length(&heap);
    let joined = concat_parts(&mut heap, TextPart::Text(left), right, &[left])?;
    assert_eq!(arena_length(&heap), arena_before.saturating_add(2));
    assert_eq!(text_content(&heap, joined), Ok("ñué"));
    assert_eq!(text_content(&heap, left), Ok("ñu"));
    Ok(())
}

#[test]
fn a_left_text_before_the_arena_end_is_copied_first() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let left = new_text(&mut heap, "ñu", false, &[])?;
    let right = new_text(&mut heap, "🦀z", false, &[left])?;
    let arena_before = arena_length(&heap);
    let joined = concat_text(&mut heap, left, right, &[left, right])?;
    assert_eq!(arena_length(&heap), arena_before.saturating_add(8));
    assert_eq!(text_content(&heap, joined), Ok("ñu🦀z"));
    assert_eq!(text_content(&heap, left), Ok("ñu"));
    assert_eq!(text_content(&heap, right), Ok("🦀z"));
    Ok(())
}

#[test]
fn the_same_handle_may_appear_on_both_sides() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let other = new_text(&mut heap, "x", false, &[])?;
    let shared = new_text(&mut heap, "ab🦀", false, &[other])?;
    let at_end = concat_text(&mut heap, shared, shared, &[shared])?;
    let not_at_end = concat_text(&mut heap, shared, shared, &[shared, at_end])?;
    let doubled = concat_text(&mut heap, at_end, at_end, &[shared, at_end, not_at_end])?;
    assert_eq!(text_content(&heap, at_end), Ok("ab🦀ab🦀"));
    assert_eq!(text_content(&heap, not_at_end), Ok("ab🦀ab🦀"));
    assert_eq!(text_content(&heap, doubled), Ok("ab🦀ab🦀ab🦀ab🦀"));
    assert_eq!(text_length(&heap, doubled), Ok(12));
    Ok(())
}

#[test]
fn concatenation_cells_match_the_cells_of_the_summed_points() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let seven = new_text(&mut heap, "ñandú🦀!", false, &[])?;
    let one = new_text(&mut heap, "é", false, &[seven])?;
    let cases = [
        (TextPart::Text(seven), TextPart::Text(one), 8),
        (TextPart::Text(seven), TextPart::Text(seven), 14),
        (TextPart::Text(one), TextPart::Character('🦀'), 2),
        (TextPart::Character('a'), TextPart::Text(seven), 8),
        (TextPart::Text(seven), TextPart::Character('b'), 8),
    ];
    for (left, right, points) in cases {
        let expected = text_cells(points)?;
        assert_eq!(concat_cells(&heap, left, right), Ok(expected));
        let allocated_before = heap_allocated_cells(&heap);
        concat_parts(&mut heap, left, right, &[seven, one])?;
        assert_eq!(
            heap_allocated_cells(&heap),
            allocated_before.saturating_add(expected)
        );
    }
    assert_eq!(text_cells(0), Ok(1));
    assert_eq!(text_cells(8), Ok(2));
    assert_eq!(text_cells(9), Ok(3));
    assert_eq!(text_cells(u64::MAX), Ok(2_305_843_009_213_693_953));
    Ok(())
}

#[test]
fn concatenating_an_absent_text_fails_without_allocating() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let present = new_text(&mut heap, "a", false, &[])?;
    let absent = TextPart::Text(Handle(0));
    let used_before = heap_used_words(&heap);
    let arena_before = arena_length(&heap);
    let pairs = [
        (absent, TextPart::Text(present)),
        (TextPart::Text(present), absent),
        (absent, TextPart::Character('🦀')),
        (absent, absent),
    ];
    for (left, right) in pairs {
        assert_eq!(
            concat_parts(&mut heap, left, right, &[present]),
            Err(MemoryError::Uninitialized)
        );
        assert_eq!(
            concat_cells(&heap, left, right),
            Err(MemoryError::Uninitialized)
        );
    }
    assert_eq!(heap_used_words(&heap), used_before);
    assert_eq!(arena_length(&heap), arena_before);
    assert_eq!(text_content(&heap, present), Ok("a"));
    Ok(())
}
