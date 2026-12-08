use super::create::{finish_header, header_with_roots, text_cells};
use super::text_length;
use crate::heap::{ExtraRoots, RootSource};
use crate::{Handle, Heap, MemoryError};

#[derive(Clone, Copy)]
pub enum TextPart {
    Text(Handle),
    Character(char),
}

pub fn concat_parts(
    heap: &mut Heap,
    left: TextPart,
    right: TextPart,
    mut roots: &[Handle],
) -> Result<Handle, MemoryError> {
    concat_parts_with_roots(heap, left, right, &mut roots)
}

pub fn concat_parts_with_roots(
    heap: &mut Heap,
    left: TextPart,
    right: TextPart,
    roots: &mut dyn RootSource,
) -> Result<Handle, MemoryError> {
    let points = length(heap, left)?
        .checked_add(length(heap, right)?)
        .ok_or(MemoryError::Resource)?;
    let target = allocate_target(heap, [left, right], points, roots)?;
    let (offset, count) = prefix(heap, left)?;
    let appended = append_part(heap, right)?;
    let count = count.checked_add(appended).ok_or(MemoryError::Resource)?;
    finish_header(heap, target, (offset, count), points)?;
    Ok(target)
}

pub fn concat_cells(heap: &Heap, left: TextPart, right: TextPart) -> Result<u64, MemoryError> {
    text_cells(
        length(heap, left)?
            .checked_add(length(heap, right)?)
            .ok_or(MemoryError::Resource)?,
    )
}

fn allocate_target(
    heap: &mut Heap,
    parts: [TextPart; 2],
    points: u64,
    roots: &mut dyn RootSource,
) -> Result<Handle, MemoryError> {
    let mut extra = [Handle(0); 2];
    let mut count = 0usize;
    for part in parts {
        if let TextPart::Text(handle) = part
            && let Some(slot) = extra.get_mut(count)
        {
            *slot = handle;
            count = count.saturating_add(1);
        }
    }
    let mut combined = ExtraRoots {
        base: roots,
        extra: extra.get(..count).unwrap_or_default(),
    };
    header_with_roots(heap, points, false, &mut combined)
}

fn prefix(heap: &mut Heap, part: TextPart) -> Result<(usize, usize), MemoryError> {
    if let TextPart::Text(handle) = part {
        let offset = usize::try_from(heap.word(handle, 2)?).map_err(|_| MemoryError::Internal)?;
        let count = usize::try_from(heap.word(handle, 3)?).map_err(|_| MemoryError::Internal)?;
        if offset.checked_add(count) == Some(heap.arena.text.len()) {
            return Ok((offset, count));
        }
    }
    let offset = heap.arena.text.len();
    Ok((offset, append_part(heap, part)?))
}

fn append_part(heap: &mut Heap, part: TextPart) -> Result<usize, MemoryError> {
    match part {
        TextPart::Text(handle) => {
            let start =
                usize::try_from(heap.word(handle, 2)?).map_err(|_| MemoryError::Internal)?;
            let count =
                usize::try_from(heap.word(handle, 3)?).map_err(|_| MemoryError::Internal)?;
            let end = start.checked_add(count).ok_or(MemoryError::Internal)?;
            if heap.arena.text.get(start..end).is_none() {
                return Err(MemoryError::Internal);
            }
            heap.arena
                .text
                .try_reserve(count)
                .map_err(|_| MemoryError::Resource)?;
            heap.arena.text.extend_from_within(start..end);
            Ok(count)
        }
        TextPart::Character(character) => {
            let mut encoded = [0_u8; 4];
            let encoded = character.encode_utf8(&mut encoded);
            heap.arena
                .text
                .try_reserve(encoded.len())
                .map_err(|_| MemoryError::Resource)?;
            heap.arena.text.push_str(encoded);
            Ok(encoded.len())
        }
    }
}

fn length(heap: &Heap, part: TextPart) -> Result<u64, MemoryError> {
    match part {
        TextPart::Text(handle) => text_length(heap, handle),
        TextPart::Character(_) => Ok(1),
    }
}
