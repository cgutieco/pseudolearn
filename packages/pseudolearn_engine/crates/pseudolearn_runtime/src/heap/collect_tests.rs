use crate::{
    Heap, MemoryError, MemoryOptions, TextCompaction, TextPart, ValueKind, concat_parts, new_array,
    new_text, text_character, text_content,
};
use pseudolearn_abi::{Handle, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET};

fn fresh_heap() -> Heap {
    Heap::new(MemoryOptions::default())
}

fn indexed_text(heap: &mut Heap, content: &str, literal: bool) -> Result<Handle, MemoryError> {
    let handle = new_text(heap, content, literal, &[])?;
    text_character(heap, handle, 64)?;
    Ok(handle)
}

fn text_index(heap: &Heap, handle: Handle) -> Result<Handle, MemoryError> {
    let word = heap.word(handle, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET)?;
    Ok(Handle(
        u32::try_from(word).map_err(|_| MemoryError::Internal)?,
    ))
}

fn free_occurrences(heap: &Heap, handle: Handle) -> usize {
    let address = usize::try_from(handle.0).unwrap_or(usize::MAX);
    heap.free
        .classes()
        .values()
        .flatten()
        .filter(|entry| **entry == address)
        .count()
}

fn is_tombstone(heap: &Heap, handle: Handle) -> bool {
    heap.blocks
        .iter()
        .find(|record| record.handle == handle)
        .is_some_and(|record| record.is_released())
}

fn released_once(heap: &Heap, handle: Handle) -> bool {
    is_tombstone(heap, handle) && free_occurrences(heap, handle) == 1
}

#[test]
fn collection_clears_surviving_text_indexes_and_releases_their_blocks() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let first_content = "ñandú".repeat(13);
    let second_content = "corazón".repeat(10);
    let first = indexed_text(&mut heap, &first_content, false)?;
    let second = indexed_text(&mut heap, &second_content, false)?;
    let first_index = text_index(&heap, first)?;
    let second_index = text_index(&heap, second)?;
    assert_ne!(first_index, Handle(0));
    assert_ne!(first_index, second_index);
    assert_eq!(heap.arena.breadcrumbs.len(), 2);
    heap.collect(&[first, second])?;
    assert_eq!(heap.word(first, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET)?, 0);
    assert_eq!(heap.word(second, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET)?, 0);
    assert!(released_once(&heap, first_index));
    assert!(released_once(&heap, second_index));
    assert!(heap.block(first_index).is_err());
    assert!(heap.arena.breadcrumbs.is_empty());
    assert_eq!(text_content(&heap, first)?, first_content);
    assert_eq!(text_content(&heap, second)?, second_content);
    Ok(())
}

#[test]
fn collection_drops_dead_texts_and_keeps_surviving_contents() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let alpha = new_text(&mut heap, "alpha", false, &[])?;
    let beta = new_text(&mut heap, "beta", false, &[])?;
    let gamma = new_text(&mut heap, "gamma", false, &[])?;
    let delta = new_text(&mut heap, "delta", false, &[])?;
    heap.collect(&[beta, delta])?;
    assert!(released_once(&heap, alpha));
    assert!(released_once(&heap, gamma));
    assert_eq!(heap.arena.text, "betadelta");
    assert_eq!(text_content(&heap, beta)?, "beta");
    assert_eq!(text_content(&heap, delta)?, "delta");
    assert_eq!(heap.live_cells, 4);
    assert_eq!(heap.allocated_cells, 0);
    Ok(())
}

#[test]
fn compact_text_reports_ranges_around_stale_arena_bytes() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let first = new_text(&mut heap, "one", false, &[])?;
    heap.arena.text.push_str("xx");
    let second = new_text(&mut heap, "two", false, &[])?;
    heap.arena.text.push_str("yyyy");
    let third = new_text(&mut heap, "three", false, &[])?;
    let compaction = heap.compact_text()?;
    assert_eq!(
        compaction,
        TextCompaction {
            ranges: vec![(0, 3, 0), (5, 8, 3), (12, 17, 6)],
            previous_length: 17,
            current_length: 11,
        }
    );
    assert_eq!(heap.arena.text, "onetwothree");
    assert_eq!(text_content(&heap, first)?, "one");
    assert_eq!(text_content(&heap, second)?, "two");
    assert_eq!(text_content(&heap, third)?, "three");
    Ok(())
}

#[test]
fn dead_text_with_index_releases_text_and_index_once() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let survivor = new_text(&mut heap, "kept", false, &[])?;
    let dead = indexed_text(&mut heap, &"ñandú".repeat(13), false)?;
    let dead_index = text_index(&heap, dead)?;
    assert_eq!(heap.collect(&[survivor]), Ok(()));
    assert!(released_once(&heap, dead));
    assert!(released_once(&heap, dead_index));
    assert!(heap.arena.breadcrumbs.is_empty());
    assert_eq!(heap.arena.text, "kept");
    assert_eq!(text_content(&heap, survivor)?, "kept");
    Ok(())
}

#[test]
fn texts_sharing_one_index_release_it_once() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let prefix_content = "ñ".repeat(65);
    let prefix = indexed_text(&mut heap, &prefix_content, false)?;
    let extended = concat_parts(
        &mut heap,
        TextPart::Text(prefix),
        TextPart::Character('é'),
        &[],
    )?;
    assert_eq!(text_character(&mut heap, extended, 65)?, 'é');
    let shared = text_index(&heap, prefix)?;
    assert_eq!(text_index(&heap, extended)?, shared);
    heap.collect(&[prefix, extended])?;
    assert!(released_once(&heap, shared));
    assert_eq!(heap.word(prefix, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET)?, 0);
    assert_eq!(
        heap.word(extended, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET)?,
        0
    );
    assert_eq!(text_content(&heap, prefix)?, prefix_content);
    assert_eq!(text_content(&heap, extended)?, format!("{prefix_content}é"));
    Ok(())
}

#[test]
fn shared_index_survives_one_dead_owner_and_is_released_once() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let prefix_content = "ñ".repeat(65);
    let prefix = indexed_text(&mut heap, &prefix_content, false)?;
    let extended = concat_parts(
        &mut heap,
        TextPart::Text(prefix),
        TextPart::Character('é'),
        &[],
    )?;
    assert_eq!(text_character(&mut heap, extended, 65)?, 'é');
    let shared = text_index(&heap, prefix)?;
    heap.collect(&[extended])?;
    assert!(released_once(&heap, prefix));
    assert!(released_once(&heap, shared));
    assert_eq!(text_content(&heap, extended)?, format!("{prefix_content}é"));
    Ok(())
}

#[test]
fn unreachable_literal_text_survives_and_its_index_is_rebuilt() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let literal_content = "año".repeat(22);
    let literal = indexed_text(&mut heap, &literal_content, true)?;
    let stale_index = text_index(&heap, literal)?;
    heap.collect(&[])?;
    assert!(heap.block(literal).is_ok());
    assert!(released_once(&heap, stale_index));
    assert_eq!(
        heap.word(literal, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET)?,
        0
    );
    assert_eq!(text_content(&heap, literal)?, literal_content);
    assert_eq!(text_character(&mut heap, literal, 64)?, 'ñ');
    assert_eq!(text_character(&mut heap, literal, 65)?, 'o');
    assert_ne!(text_index(&heap, literal)?, Handle(0));
    Ok(())
}

#[test]
fn collection_without_texts_releases_dead_blocks_only() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let kept = new_array(&mut heap, ValueKind::Integer, &[3], &[])?;
    let dropped = new_array(&mut heap, ValueKind::Integer, &[2], &[])?;
    heap.collect(&[kept])?;
    assert!(heap.block(kept).is_ok());
    assert!(released_once(&heap, dropped));
    assert!(heap.arena.text.is_empty());
    assert!(heap.arena.breadcrumbs.is_empty());
    Ok(())
}

#[test]
fn collection_of_empty_heap_succeeds() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    heap.collect(&[])?;
    assert!(heap.blocks.is_empty());
    assert!(heap.free.classes().is_empty());
    assert_eq!(heap.live_cells, 0);
    Ok(())
}

#[test]
fn collection_keeps_every_literal_text_untouched() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let first = new_text(&mut heap, "uno", true, &[])?;
    let second = new_text(&mut heap, "dos", true, &[])?;
    heap.collect(&[])?;
    assert!(heap.block(first).is_ok());
    assert!(heap.block(second).is_ok());
    assert!(heap.free.classes().is_empty());
    assert_eq!(heap.arena.text, "unodos");
    assert_eq!(text_content(&heap, second)?, "dos");
    Ok(())
}

#[test]
fn compact_text_alone_releases_indexes_but_keeps_dead_blocks() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let unreachable = new_array(&mut heap, ValueKind::Integer, &[4], &[])?;
    heap.arena.text.push_str("zz");
    let content = "ñandú".repeat(13);
    let indexed = indexed_text(&mut heap, &content, false)?;
    let index = text_index(&heap, indexed)?;
    let compaction = heap.compact_text()?;
    assert_eq!(compaction.ranges, vec![(2, 93, 0)]);
    assert_eq!(compaction.previous_length, 93);
    assert_eq!(compaction.current_length, 91);
    assert!(heap.block(unreachable).is_ok());
    assert!(heap.block(indexed).is_ok());
    assert!(released_once(&heap, index));
    assert_eq!(
        heap.word(indexed, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET)?,
        0
    );
    assert!(heap.arena.breadcrumbs.is_empty());
    assert_eq!(text_content(&heap, indexed)?, content);
    Ok(())
}

#[test]
fn compact_text_on_empty_heap_reports_nothing() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let compaction = heap.compact_text()?;
    assert_eq!(
        compaction,
        TextCompaction {
            ranges: Vec::new(),
            previous_length: 0,
            current_length: 0,
        }
    );
    Ok(())
}
