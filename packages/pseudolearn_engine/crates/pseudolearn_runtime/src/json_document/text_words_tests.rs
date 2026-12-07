use super::text_words::{pack_text_words, read_text_bytes};
use crate::heap::{AllocationRequest, Shape};
use crate::{Handle, Heap, MemoryError, MemoryOptions};
use pseudolearn_abi::COMMON_HEADER_WORDS;
use pseudolearn_abi::json_layout::{
    JSON_BLOCK_HEADER_WORDS, JSON_BLOCK_NODE_COUNT_WORD_OFFSET, JSON_BLOCK_TEXT_LENGTH_WORD_OFFSET,
};

fn allocate_text_block(heap: &mut Heap, text: &[u8]) -> Result<(Handle, usize), MemoryError> {
    let text_words = text
        .len()
        .checked_add(7)
        .and_then(|value| value.checked_div(8))
        .ok_or(MemoryError::Resource)?;
    let payload = COMMON_HEADER_WORDS
        .checked_add(JSON_BLOCK_HEADER_WORDS)
        .ok_or(MemoryError::Resource)?;
    let block = heap.allocate(
        AllocationRequest {
            shape: Shape::JsonBlock,
            payload,
            elements: text_words,
            auxiliary: 0,
            cells: u64::try_from(text_words).map_err(|_| MemoryError::Resource)?,
            literal: false,
        },
        &[],
    )?;
    heap.store(block, JSON_BLOCK_NODE_COUNT_WORD_OFFSET, 0)?;
    heap.store(
        block,
        JSON_BLOCK_TEXT_LENGTH_WORD_OFFSET,
        u64::try_from(text.len()).map_err(|_| MemoryError::Resource)?,
    )?;
    Ok((block, payload))
}

fn byte_by_byte_pack(
    heap: &mut Heap,
    block: Handle,
    text_start: usize,
    text: &[u8],
) -> Result<(), MemoryError> {
    for (index, byte) in text.iter().copied().enumerate() {
        let word_offset = text_start
            .checked_add(index.checked_div(8).ok_or(MemoryError::Internal)?)
            .ok_or(MemoryError::Resource)?;
        let shift = u32::try_from(index.checked_rem(8).ok_or(MemoryError::Internal)?)
            .map_err(|_| MemoryError::Internal)?
            .checked_mul(8)
            .ok_or(MemoryError::Internal)?;
        let word = heap.word(block, word_offset)?
            | u64::from(byte)
                .checked_shl(shift)
                .ok_or(MemoryError::Internal)?;
        heap.store(block, word_offset, word)?;
    }
    Ok(())
}

#[test]
fn packed_words_match_byte_by_byte_across_boundary_lengths() -> Result<(), MemoryError> {
    for length in [0_usize, 1, 7, 8, 9, 64, 65] {
        let sample: Vec<u8> = (0..length)
            .map(|ordinal| {
                u8::try_from((ordinal.saturating_mul(37)).saturating_add(3)).unwrap_or(0)
            })
            .collect();
        let mut word_heap = Heap::new(MemoryOptions::default());
        let mut byte_heap = Heap::new(MemoryOptions::default());
        let (word_block, word_start) = allocate_text_block(&mut word_heap, &sample)?;
        let (byte_block, byte_start) = allocate_text_block(&mut byte_heap, &sample)?;
        pack_text_words(&mut word_heap, word_block, word_start, &sample)?;
        byte_by_byte_pack(&mut byte_heap, byte_block, byte_start, &sample)?;
        assert_eq!(word_heap, byte_heap);
        assert_eq!(read_text_bytes(&word_heap, word_block, 0, length)?, sample);
    }
    Ok(())
}

#[test]
fn multibyte_utf8_split_across_words_round_trips_on_every_slice() -> Result<(), MemoryError> {
    let text = "123456😀ñ€78901234567890";
    let bytes = text.as_bytes();
    let mut heap = Heap::new(MemoryOptions::default());
    let (block, start) = allocate_text_block(&mut heap, bytes)?;
    pack_text_words(&mut heap, block, start, bytes)?;
    assert_eq!(read_text_bytes(&heap, block, 0, bytes.len())?, bytes);
    assert_eq!(read_text_bytes(&heap, block, 6, 4)?, "😀".as_bytes());
    assert_eq!(read_text_bytes(&heap, block, 10, 5)?, "ñ€".as_bytes());
    assert_eq!(
        read_text_bytes(&heap, block, bytes.len(), 0)?,
        Vec::<u8>::new()
    );
    assert_eq!(
        read_text_bytes(&heap, block, bytes.len(), 1),
        Err(MemoryError::Internal)
    );
    Ok(())
}
