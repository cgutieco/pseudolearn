use crate::{
    Heap, MemoryError, MemoryOptions, TextCompaction, TextPart, concat_parts, new_text,
    text_character, text_content,
};
use pseudolearn_abi::{
    Handle, STRING_ARENA_BYTE_COUNT_WORD_OFFSET, STRING_ARENA_BYTE_OFFSET_WORD_OFFSET,
};

fn fresh_heap() -> Heap {
    Heap::new(MemoryOptions::default())
}

fn append_character(
    heap: &mut Heap,
    handle: Handle,
    character: char,
) -> Result<Handle, MemoryError> {
    concat_parts(
        heap,
        TextPart::Text(handle),
        TextPart::Character(character),
        &[],
    )
}

fn arena_offset(heap: &Heap, handle: Handle) -> Result<u64, MemoryError> {
    heap.word(handle, STRING_ARENA_BYTE_OFFSET_WORD_OFFSET)
}

#[test]
fn chained_prefixes_keep_contents_after_compaction() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    new_text(&mut heap, "xx", false, &[])?;
    let root = new_text(&mut heap, "ab", false, &[])?;
    let middle = append_character(&mut heap, root, 'c')?;
    let longest = append_character(&mut heap, middle, 'd')?;
    new_text(&mut heap, "yyy", false, &[])?;
    let other = new_text(&mut heap, "ef", false, &[])?;
    let other_longer = append_character(&mut heap, other, 'g')?;
    assert_eq!(heap.arena.text, "xxabcdyyyefg");
    let compaction = heap.compact_text_handles(&[root, middle, longest, other, other_longer])?;
    assert_eq!(
        compaction,
        TextCompaction {
            ranges: vec![(2, 6, 0), (9, 12, 4)],
            previous_length: 12,
            current_length: 7,
        }
    );
    assert_eq!(heap.arena.text, "abcdefg");
    assert_eq!(text_content(&heap, root)?, "ab");
    assert_eq!(text_content(&heap, middle)?, "abc");
    assert_eq!(text_content(&heap, longest)?, "abcd");
    assert_eq!(text_content(&heap, other)?, "ef");
    assert_eq!(text_content(&heap, other_longer)?, "efg");
    assert_eq!(arena_offset(&heap, longest)?, 0);
    assert_eq!(arena_offset(&heap, other_longer)?, 4);
    Ok(())
}

#[test]
fn chained_prefixes_survive_a_full_collection() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    new_text(&mut heap, "dead", false, &[])?;
    let root = new_text(&mut heap, "ñ", false, &[])?;
    let middle = append_character(&mut heap, root, 'a')?;
    let longest = append_character(&mut heap, middle, 'ü')?;
    heap.collect(&[root, longest])?;
    assert_eq!(heap.arena.text, "ñaü");
    assert_eq!(text_content(&heap, root)?, "ñ");
    assert_eq!(text_content(&heap, longest)?, "ñaü");
    assert_eq!(text_character(&mut heap, longest, 2)?, 'ü');
    Ok(())
}

#[test]
fn offset_beyond_arena_is_an_internal_error() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let handle = new_text(&mut heap, "abc", false, &[])?;
    heap.store(handle, STRING_ARENA_BYTE_OFFSET_WORD_OFFSET, 1000)?;
    assert_eq!(
        heap.compact_text_handles(&[handle]),
        Err(MemoryError::Internal)
    );
    Ok(())
}

#[test]
fn length_beyond_arena_is_an_internal_error() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let handle = new_text(&mut heap, "abc", false, &[])?;
    heap.store(handle, STRING_ARENA_BYTE_COUNT_WORD_OFFSET, 64)?;
    assert_eq!(heap.compact_text(), Err(MemoryError::Internal));
    Ok(())
}

#[test]
fn overflowing_range_is_an_internal_error() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let handle = new_text(&mut heap, "abc", false, &[])?;
    heap.store(handle, STRING_ARENA_BYTE_OFFSET_WORD_OFFSET, u64::MAX)?;
    heap.store(handle, STRING_ARENA_BYTE_COUNT_WORD_OFFSET, 2)?;
    assert_eq!(
        heap.compact_text_handles(&[handle]),
        Err(MemoryError::Internal)
    );
    Ok(())
}

#[test]
fn range_splitting_a_character_is_an_internal_error() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    new_text(&mut heap, "xx", false, &[])?;
    let handle = new_text(&mut heap, "ñ", false, &[])?;
    heap.store(handle, STRING_ARENA_BYTE_COUNT_WORD_OFFSET, 1)?;
    assert_eq!(
        heap.compact_text_handles(&[handle]),
        Err(MemoryError::Internal)
    );
    assert_eq!(heap.arena.text, "xxñ");
    Ok(())
}

#[test]
fn arena_without_gaps_takes_the_shortcut() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let first = new_text(&mut heap, "abc", false, &[])?;
    let second = new_text(&mut heap, "déf", false, &[])?;
    let compaction = heap.compact_text_handles(&[second, first])?;
    assert_eq!(
        compaction,
        TextCompaction {
            ranges: vec![(0, 7, 0)],
            previous_length: 7,
            current_length: 7,
        }
    );
    assert_eq!(heap.arena.text, "abcdéf");
    assert_eq!(arena_offset(&heap, first)?, 0);
    assert_eq!(arena_offset(&heap, second)?, 3);
    Ok(())
}

#[test]
fn all_texts_dead_leave_an_empty_arena() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    new_text(&mut heap, "gone", false, &[])?;
    new_text(&mut heap, "también", false, &[])?;
    let compaction = heap.compact_text_handles(&[])?;
    assert_eq!(
        compaction,
        TextCompaction {
            ranges: Vec::new(),
            previous_length: 12,
            current_length: 0,
        }
    );
    assert!(heap.arena.text.is_empty());
    Ok(())
}

#[test]
fn collection_of_only_dead_texts_empties_the_arena() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    new_text(&mut heap, "gone", false, &[])?;
    new_text(&mut heap, "ido", false, &[])?;
    heap.collect(&[])?;
    assert!(heap.arena.text.is_empty());
    Ok(())
}

#[test]
fn non_ascii_text_next_to_removed_gaps_keeps_its_bytes() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    new_text(&mut heap, "xx", false, &[])?;
    let word = new_text(&mut heap, "ñandú", false, &[])?;
    new_text(&mut heap, "yy", false, &[])?;
    let accent = new_text(&mut heap, "é", false, &[])?;
    let compaction = heap.compact_text_handles(&[accent, word])?;
    assert_eq!(compaction.ranges, vec![(2, 9, 0), (11, 13, 7)]);
    assert_eq!(compaction.current_length, 9);
    assert_eq!(heap.arena.text, "ñandúé");
    assert_eq!(text_content(&heap, word)?, "ñandú");
    assert_eq!(text_content(&heap, accent)?, "é");
    assert_eq!(text_character(&mut heap, word, 4)?, 'ú');
    Ok(())
}

#[test]
fn empty_texts_at_the_arena_end_are_relocated() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let kept = new_text(&mut heap, "abc", false, &[])?;
    new_text(&mut heap, "zz", false, &[])?;
    let first_empty = new_text(&mut heap, "", false, &[])?;
    let second_empty = new_text(&mut heap, "", false, &[])?;
    let compaction = heap.compact_text_handles(&[second_empty, kept, first_empty])?;
    assert_eq!(compaction.ranges, vec![(0, 3, 0), (5, 5, 3)]);
    assert_eq!(compaction.current_length, 3);
    assert_eq!(heap.arena.text, "abc");
    assert_eq!(arena_offset(&heap, first_empty)?, 3);
    assert_eq!(arena_offset(&heap, second_empty)?, 3);
    assert_eq!(text_content(&heap, first_empty)?, "");
    assert_eq!(text_content(&heap, second_empty)?, "");
    assert_eq!(text_content(&heap, kept)?, "abc");
    Ok(())
}

#[test]
fn single_empty_text_in_empty_arena_takes_the_shortcut() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let empty = new_text(&mut heap, "", false, &[])?;
    let compaction = heap.compact_text_handles(&[empty])?;
    assert_eq!(compaction.ranges, vec![(0, 0, 0)]);
    assert_eq!(compaction.current_length, 0);
    assert_eq!(text_content(&heap, empty)?, "");
    Ok(())
}
