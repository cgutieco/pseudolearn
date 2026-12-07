use crate::{EffectTape, ReproducibilityStatus, TapeEntry};

pub(crate) fn entry_bytes(entry: &TapeEntry) -> usize {
    let mut counter = crate::tape_writers::ByteCounter::new();
    match serde_json::to_writer(&mut counter, entry) {
        Ok(()) => counter.total(),
        Err(_) => usize::MAX,
    }
}

pub(crate) fn requested_fits(tape: &EffectTape, entry: &mut TapeEntry) -> bool {
    let position = u64::try_from(tape.entries.len())
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    entry.delivery_seq = (entry.effect_seq != position).then_some(position);
    if entry.secret_reference.is_some() {
        entry.payload_bytes.clear();
    }
    entry.entry_hash = crate::TapeDigest::from_sha256([0u8; 32]);
    let status = tape.status_after(entry);
    let added = entry_bytes(entry).saturating_add(usize::from(!tape.entries.is_empty()));
    let next = tape
        .budget
        .current_bytes
        .saturating_add(added)
        .saturating_sub(tape.status.as_str().len())
        .saturating_add(status.as_str().len());
    next <= tape.budget.max_bytes
}

pub(crate) fn set_status(tape: &mut EffectTape, status: ReproducibilityStatus) {
    tape.budget.current_bytes = tape
        .budget
        .current_bytes
        .checked_sub(tape.status.as_str().len())
        .and_then(|bytes| bytes.checked_add(status.as_str().len()))
        .unwrap_or(usize::MAX);
    tape.status = status;
}

pub(crate) fn pop(tape: &mut EffectTape) {
    if let Some(entry) = tape.entries.pop() {
        let bytes = entry_bytes(&entry).saturating_add(usize::from(!tape.entries.is_empty()));
        tape.budget.current_bytes = tape.budget.current_bytes.saturating_sub(bytes);
    }
}

pub(crate) fn truncate(tape: &mut EffectTape) {
    set_status(tape, ReproducibilityStatus::NonReproducibleTruncated);
    while tape.budget.current_bytes > tape.budget.max_bytes && !tape.entries.is_empty() {
        pop(tape);
    }
}
