use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::json_layout::JSON_BLOCK_TEXT_LENGTH_WORD_OFFSET;

pub(super) fn pack_text_words(
    heap: &mut Heap,
    block: Handle,
    text_start: usize,
    text: &[u8],
) -> Result<(), MemoryError> {
    for (word_index, chunk) in text.chunks(8).enumerate() {
        let mut lane = [0_u8; 8];
        for (slot, byte) in lane.iter_mut().zip(chunk.iter().copied()) {
            *slot = byte;
        }
        let word_offset = text_start
            .checked_add(word_index)
            .ok_or(MemoryError::Resource)?;
        heap.store(block, word_offset, u64::from_le_bytes(lane))?;
    }
    Ok(())
}

pub(super) fn read_text_bytes(
    heap: &Heap,
    block: Handle,
    offset: usize,
    length: usize,
) -> Result<Vec<u8>, MemoryError> {
    let mut bytes = Vec::new();
    read_text_into(heap, block, (offset, length), &mut bytes)?;
    Ok(bytes)
}

pub(super) fn read_text_into(
    heap: &Heap,
    block: Handle,
    span: (usize, usize),
    destination: &mut Vec<u8>,
) -> Result<(), MemoryError> {
    let (offset, length) = span;
    let text_length = usize::try_from(heap.word(block, JSON_BLOCK_TEXT_LENGTH_WORD_OFFSET)?)
        .map_err(|_| MemoryError::Internal)?;
    let end = offset.checked_add(length).ok_or(MemoryError::Internal)?;
    if end > text_length {
        return Err(MemoryError::Internal);
    }
    if length == 0 {
        return Ok(());
    }
    let text_start = super::heap::text_start(heap, block)?;
    destination
        .try_reserve(length)
        .map_err(|_| MemoryError::Resource)?;
    copy_word_slices(heap, block, (text_start, offset, end), destination)
}

fn copy_word_slices(
    heap: &Heap,
    block: Handle,
    bounds: (usize, usize, usize),
    destination: &mut Vec<u8>,
) -> Result<(), MemoryError> {
    let (text_start, mut cursor, end) = bounds;
    while cursor < end {
        let word_index = cursor.checked_div(8).ok_or(MemoryError::Internal)?;
        let byte_start = cursor.checked_rem(8).ok_or(MemoryError::Internal)?;
        let available = 8_usize
            .checked_sub(byte_start)
            .ok_or(MemoryError::Internal)?;
        let remaining = end.checked_sub(cursor).ok_or(MemoryError::Internal)?;
        let take = available.min(remaining);
        let word_offset = text_start
            .checked_add(word_index)
            .ok_or(MemoryError::Internal)?;
        let lane = heap.word(block, word_offset)?.to_le_bytes();
        let byte_end = byte_start.checked_add(take).ok_or(MemoryError::Internal)?;
        let slice = lane
            .get(byte_start..byte_end)
            .ok_or(MemoryError::Internal)?;
        destination.extend_from_slice(slice);
        cursor = cursor.checked_add(take).ok_or(MemoryError::Internal)?;
    }
    Ok(())
}
