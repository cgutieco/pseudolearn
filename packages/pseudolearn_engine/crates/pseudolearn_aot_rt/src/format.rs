use crate::engine::AotEngine;
use crate::trap::Trap;
use pseudolearn_abi::Handle;
use pseudolearn_library::{BooleanLexemes, PrimitiveValue, format_value};
use pseudolearn_runtime::{ValueKind, text_content};

pub(crate) fn handle_of(word: u64) -> Result<Handle, Trap> {
    u32::try_from(word)
        .map(Handle)
        .map_err(|_| Trap::named("internalFault"))
}

pub(crate) fn format_word(
    engine: &AotEngine,
    word: u64,
    (kind, profile_index): (ValueKind, usize),
) -> Result<String, Trap> {
    let mut bytes = Vec::new();
    format_word_into(engine, word, (kind, profile_index), &mut bytes)?;
    String::from_utf8(bytes).map_err(|_| Trap::named("internalFault"))
}

pub(crate) fn format_word_into(
    engine: &AotEngine,
    word: u64,
    (kind, profile_index): (ValueKind, usize),
    target: &mut Vec<u8>,
) -> Result<(), Trap> {
    use std::io::Write;
    let words = engine.boolean_words_for(profile_index);
    match kind {
        ValueKind::Integer => {
            let _written = write!(target, "{}", i64::from_ne_bytes(word.to_ne_bytes()));
        }
        ValueKind::Real => format_real_into(word, words, target)?,
        ValueKind::Boolean => {
            let text = if word != 0 {
                &words.truth
            } else {
                &words.falsity
            };
            target.extend_from_slice(text.as_bytes());
        }
        ValueKind::Character => {
            let mut encoded = [0u8; 4];
            target.extend_from_slice(character_of(word)?.encode_utf8(&mut encoded).as_bytes());
        }
        ValueKind::Reference => {
            target.extend_from_slice(text_content(&engine.heap, handle_of(word)?)?.as_bytes());
        }
    }
    Ok(())
}

fn format_real_into(
    word: u64,
    words: &crate::config::BooleanWords,
    target: &mut Vec<u8>,
) -> Result<(), Trap> {
    let lexemes = BooleanLexemes {
        truth: &words.truth,
        falsity: &words.falsity,
    };
    let formatted = format_value(PrimitiveValue::Real(finite(f64::from_bits(word))?), lexemes);
    target.extend_from_slice(formatted.as_bytes());
    Ok(())
}

pub(crate) fn character_of(word: u64) -> Result<char, Trap> {
    u32::try_from(word)
        .ok()
        .and_then(char::from_u32)
        .ok_or_else(|| Trap::named("internalFault"))
}

fn finite(value: f64) -> Result<f64, Trap> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Trap::named("nonFiniteRealResult"))
    }
}
