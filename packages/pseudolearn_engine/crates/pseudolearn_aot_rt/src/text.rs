use crate::context::AotRuntimeContext;
use crate::format::{character_of, format_word, handle_of};
use crate::guard::{Entry, borrow_slice, run_entry};
use crate::kinds::{CHARACTER_OPERAND_FLAG, kind_code, kind_from_code, profile_index};
use crate::trap::Trap;
use pseudolearn_library::{parse_integer, parse_real};
use pseudolearn_runtime::{
    TextPart, ValueKind, compare_text, concat_cells, concat_parts, new_ascii_text, new_text,
    text_cells, text_character, text_content, text_length,
};
use std::cmp::Ordering;

pub const TEXT_LENGTH: u32 = 0;
pub const TEXT_TO_INTEGER: u32 = 1;
pub const TEXT_TO_REAL: u32 = 2;

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_text_literal(
    context: *mut AotRuntimeContext,
    site: u32,
    bytes: *const u8,
    length: usize,
) -> u32 {
    let content = borrow_slice(bytes, length);
    run_entry(context, site, |entry| text_literal(entry, content))
}

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_text_literal_slot(
    context: *mut AotRuntimeContext,
    site: u32,
    bytes: *const u8,
    ordinal_and_length: u64,
) -> u32 {
    let length = usize::try_from(ordinal_and_length & 0xffff_ffff).unwrap_or(usize::MAX);
    let ordinal = usize::try_from(ordinal_and_length >> 32).unwrap_or(usize::MAX);
    let content = borrow_slice(bytes, length);
    run_entry(context, site, |entry| {
        let handle_word = text_literal(entry, content)?;
        let handle = u32::try_from(handle_word).map_err(|_| Trap::named("internalFault"))?;
        let needed = ordinal
            .checked_add(1)
            .ok_or_else(|| Trap::named("internalFault"))?;
        if entry.engine.literal_handles.len() < needed {
            let growth = needed.saturating_sub(entry.engine.literal_handles.len());
            entry
                .engine
                .literal_handles
                .try_reserve(growth)
                .map_err(|_| pseudolearn_runtime::MemoryError::Resource)?;
            entry.engine.literal_handles.resize(needed, 0);
        }
        if let Some(slot) = entry.engine.literal_handles.get_mut(ordinal) {
            *slot = handle;
        }
        Ok(handle_word)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_text_concat(
    context: *mut AotRuntimeContext,
    site: u32,
    left: u64,
    right: u64,
) -> u32 {
    run_entry(context, site, |entry| text_concat(entry, left, right))
}

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_text_format(
    context: *mut AotRuntimeContext,
    site: u32,
    word: u64,
    descriptor: u32,
) -> u32 {
    run_entry(context, site, |entry| text_format(entry, word, descriptor))
}

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_text_query(
    context: *mut AotRuntimeContext,
    site: u32,
    operation: u32,
    handle: u64,
) -> u32 {
    run_entry(context, site, |entry| text_query(entry, operation, handle))
}

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_text_character(
    context: *mut AotRuntimeContext,
    site: u32,
    handle: u64,
    position: i64,
) -> u32 {
    run_entry(context, site, |entry| {
        let owner = handle_of(handle)?;
        let length = text_length(&entry.engine.heap, owner)?;
        let character =
            text_character(&mut entry.engine.heap, owner, position).map_err(|error| {
                let trap: Trap = error.into();
                trap.argument("position", position)
                    .argument("length", length)
            })?;
        Ok(u64::from(u32::from(character)))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_text_compare(
    context: *mut AotRuntimeContext,
    site: u32,
    left: u64,
    right: u64,
) -> u32 {
    run_entry(context, site, |entry| {
        let ordering = compare_parts(entry, operand(left)?, operand(right)?)?;
        let sign: i64 = match ordering {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        };
        Ok(u64::from_ne_bytes(sign.to_ne_bytes()))
    })
}

fn compare_parts(entry: &Entry<'_>, left: TextPart, right: TextPart) -> Result<Ordering, Trap> {
    let heap = &entry.engine.heap;
    let mut buffer = [0_u8; 4];
    Ok(match (left, right) {
        (TextPart::Text(first), TextPart::Text(second)) => compare_text(heap, first, second)?,
        (TextPart::Character(first), TextPart::Character(second)) => first.cmp(&second),
        (TextPart::Text(first), TextPart::Character(second)) => {
            text_content(heap, first)?.cmp(&*second.encode_utf8(&mut buffer))
        }
        (TextPart::Character(first), TextPart::Text(second)) => {
            (*first.encode_utf8(&mut buffer)).cmp(text_content(heap, second)?)
        }
    })
}

fn text_literal(entry: &mut Entry<'_>, content: Option<&[u8]>) -> Result<u64, Trap> {
    let bytes = content.ok_or_else(|| Trap::named("internalFault"))?;
    if let Some(handle) = entry.engine.literal_texts.get(bytes) {
        return Ok(u64::from(handle.0));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Trap::named("internalFault"))?;
    let roots = entry.allocation_roots(0)?;
    let handle = new_text(&mut entry.engine.heap, text, true, &roots)?;
    entry
        .engine
        .literal_texts
        .try_reserve(1)
        .map_err(|_| pseudolearn_runtime::MemoryError::Resource)?;
    entry.engine.literal_texts.insert(Box::from(bytes), handle);
    Ok(u64::from(handle.0))
}

fn operand(word: u64) -> Result<TextPart, Trap> {
    let low = word & 0xffff_ffff;
    if word & CHARACTER_OPERAND_FLAG != 0 {
        return Ok(TextPart::Character(character_of(low)?));
    }
    Ok(TextPart::Text(handle_of(low)?))
}

fn text_concat(entry: &mut Entry<'_>, left: u64, right: u64) -> Result<u64, Trap> {
    let (left, right) = (operand(left)?, operand(right)?);
    let roots = entry.allocation_roots(concat_cells(&entry.engine.heap, left, right)?)?;
    let handle = concat_parts(&mut entry.engine.heap, left, right, &roots)?;
    Ok(u64::from(handle.0))
}

fn text_format(entry: &mut Entry<'_>, word: u64, descriptor: u32) -> Result<u64, Trap> {
    let kind = kind_from_code(kind_code(descriptor))?;
    if kind == ValueKind::Integer {
        return format_integer_text(entry, i64::from_ne_bytes(word.to_ne_bytes()));
    }
    let text = format_word(entry.engine, word, (kind, profile_index(descriptor)))?;
    let points = u64::try_from(text.chars().count()).unwrap_or(u64::MAX);
    let roots = entry.allocation_roots(text_cells(points)?)?;
    let handle = new_text(&mut entry.engine.heap, &text, false, &roots)?;
    Ok(u64::from(handle.0))
}

fn format_integer_text(entry: &mut Entry<'_>, value: i64) -> Result<u64, Trap> {
    let mut digits = [0_u8; 20];
    let mut cursor = digits.len();
    let mut remaining = value.unsigned_abs();
    loop {
        cursor = cursor
            .checked_sub(1)
            .ok_or_else(|| Trap::named("internalFault"))?;
        let digit = u8::try_from(remaining % 10).map_err(|_| Trap::named("internalFault"))?;
        if let Some(slot) = digits.get_mut(cursor) {
            *slot = b'0'.saturating_add(digit);
        }
        remaining /= 10;
        if remaining == 0 {
            break;
        }
    }
    if value < 0 {
        cursor = cursor
            .checked_sub(1)
            .ok_or_else(|| Trap::named("internalFault"))?;
        if let Some(slot) = digits.get_mut(cursor) {
            *slot = b'-';
        }
    }
    let slice = digits
        .get(cursor..)
        .ok_or_else(|| Trap::named("internalFault"))?;
    let text = std::str::from_utf8(slice).map_err(|_| Trap::named("internalFault"))?;
    let points = u64::try_from(text.len()).map_err(|_| Trap::named("internalFault"))?;
    let roots = entry.allocation_roots(text_cells(points)?)?;
    let handle = new_ascii_text(&mut entry.engine.heap, text, false, &roots)?;
    Ok(u64::from(handle.0))
}

fn text_query(entry: &mut Entry<'_>, operation: u32, handle: u64) -> Result<u64, Trap> {
    let handle = handle_of(handle)?;
    if operation == TEXT_LENGTH {
        return Ok(text_length(&entry.engine.heap, handle)?);
    }
    let text = text_content(&entry.engine.heap, handle)?;
    let conversion = || Trap::named("stringToNumberConversionFailed").argument("lexeme", text);
    match operation {
        TEXT_TO_INTEGER => parse_integer(text)
            .map(|number| u64::from_ne_bytes(number.to_ne_bytes()))
            .map_err(|_| conversion()),
        TEXT_TO_REAL => parse_real(text).map(f64::to_bits).map_err(|_| conversion()),
        _ => Err(Trap::named("internalFault")),
    }
}
