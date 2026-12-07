use crate::{Heap, MemoryError, MemoryOptions, new_text, text_character};
use pseudolearn_abi::{Handle, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET};

fn fresh_heap() -> Heap {
    Heap::new(MemoryOptions::default())
}

fn text_index(heap: &Heap, handle: Handle) -> Result<Handle, MemoryError> {
    let word = heap.word(handle, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET)?;
    Ok(Handle(
        u32::try_from(word).map_err(|_| MemoryError::Internal)?,
    ))
}

fn live_blocks(heap: &Heap) -> usize {
    heap.live_blocks().count()
}

fn released_once(heap: &Heap, handle: Handle) -> bool {
    let address = usize::try_from(handle.0).unwrap_or(usize::MAX);
    let tombstone = heap
        .blocks
        .iter()
        .find(|record| record.handle == handle)
        .is_some_and(|record| record.is_released());
    let entries = heap
        .free
        .classes()
        .values()
        .flatten()
        .filter(|entry| **entry == address)
        .count();
    tombstone && entries == 1
}

#[test]
fn first_block_positions_publish_no_index() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let text = new_text(&mut heap, &"ñ".repeat(64), false, &[])?;
    assert_eq!(text_character(&mut heap, text, 0)?, 'ñ');
    assert_eq!(text_character(&mut heap, text, 63)?, 'ñ');
    assert_eq!(text_index(&heap, text)?, Handle(0));
    assert!(heap.arena.breadcrumbs.is_empty());
    assert_eq!(heap.blocks.len(), 1);
    Ok(())
}

#[test]
fn a_position_past_the_first_block_publishes_one_index() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let text = new_text(&mut heap, &format!("{}é", "ñ".repeat(64)), false, &[])?;
    let before = live_blocks(&heap);
    assert_eq!(text_character(&mut heap, text, 64)?, 'é');
    assert_ne!(text_index(&heap, text)?, Handle(0));
    assert_eq!(heap.arena.breadcrumbs.len(), 1);
    assert_eq!(live_blocks(&heap), before + 1);
    Ok(())
}

#[test]
fn out_of_range_positions_allocate_nothing() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let text = new_text(&mut heap, &"ñ".repeat(64), false, &[])?;
    let empty = new_text(&mut heap, "", false, &[])?;
    let (blocks, used) = (heap.blocks.len(), heap.used);
    for (handle, position) in [(text, 64), (text, -1), (empty, 0)] {
        assert_eq!(
            text_character(&mut heap, handle, position),
            Err(MemoryError::StringPositionOutOfRange)
        );
    }
    assert_eq!((heap.blocks.len(), heap.used), (blocks, used));
    assert!(heap.arena.breadcrumbs.is_empty());
    Ok(())
}

#[test]
fn a_grown_index_leaves_the_replaced_block_to_the_next_collection() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let text = new_text(&mut heap, &"ñ".repeat(200), false, &[])?;
    text_character(&mut heap, text, 64)?;
    let replaced = text_index(&heap, text)?;
    text_character(&mut heap, text, 128)?;
    let grown = text_index(&heap, text)?;
    assert_ne!(replaced, grown);
    assert!(heap.block(replaced).is_ok());
    let used = heap.used;
    heap.collect(&[text])?;
    assert!(released_once(&heap, replaced));
    assert!(released_once(&heap, grown));
    assert_eq!(text_character(&mut heap, text, 128)?, 'ñ');
    assert_eq!(heap.used, used);
    Ok(())
}

#[test]
fn churning_indexed_texts_keeps_words_and_registry_bounded() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions {
        collection_minimum: 64,
        ..MemoryOptions::default()
    });
    let content = "ñ".repeat(100);
    let mut checkpoint = (0, 0);
    for iteration in 0..10_000 {
        let text = new_text(&mut heap, &content, false, &[])?;
        assert_eq!(text_character(&mut heap, text, 99)?, 'ñ');
        if iteration == 2_000 {
            checkpoint = (heap.used, heap.blocks.len());
        }
    }
    assert!(heap.used <= checkpoint.0);
    assert!(heap.blocks.len() <= checkpoint.1);
    Ok(())
}

#[test]
fn a_reindexed_literal_reuses_its_released_block() -> Result<(), MemoryError> {
    let mut heap = fresh_heap();
    let literal = new_text(&mut heap, &"ñ".repeat(130), true, &[])?;
    text_character(&mut heap, literal, 100)?;
    heap.collect(&[])?;
    assert_eq!(text_index(&heap, literal)?, Handle(0));
    assert_eq!(text_character(&mut heap, literal, 129)?, 'ñ');
    let used = heap.used;
    heap.collect(&[])?;
    assert_eq!(text_character(&mut heap, literal, 129)?, 'ñ');
    assert_eq!(heap.used, used);
    assert_eq!(heap.arena.breadcrumbs.len(), 1);
    Ok(())
}
