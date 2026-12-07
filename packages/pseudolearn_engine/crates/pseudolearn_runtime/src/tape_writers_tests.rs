use crate::tape_oracle_tests::{
    reference_entry_bytes, reference_entry_hash, reference_hex, sample_wire_entries,
    wire_to_tape_entry,
};
use crate::tape_writers::{ByteCounter, DigestWriter};
use sha2::{Digest, Sha256};
use std::io::Write;

#[test]
fn byte_counter_starts_at_zero_when_unused() {
    let counter = ByteCounter::new();
    assert_eq!(counter.total(), 0);
}

#[test]
fn byte_counter_matches_serialized_vector_length() {
    let mut counter = ByteCounter::new();
    let payload = ("hello", vec![1u8, 2, 3, 255], Some(42u64));
    let expected = serde_json::to_vec(&payload).map_or(0, |bytes| bytes.len());
    assert!(serde_json::to_writer(&mut counter, &payload).is_ok());
    assert_eq!(counter.total(), expected);
}

#[test]
fn byte_counter_saturates_near_usize_maximum() {
    let mut counter = ByteCounter::with_total(usize::MAX.saturating_sub(2));
    assert!(counter.write_all(&[0u8; 4]).is_ok());
    assert_eq!(counter.total(), usize::MAX);
    assert!(counter.flush().is_ok());
}

#[test]
fn digest_writer_matches_direct_sha256_update() {
    let mut direct = Sha256::new();
    direct.update(b"alpha");
    direct.update(b"beta");
    let mut streamed = Sha256::new();
    let mut writer = DigestWriter::new(&mut streamed);
    assert!(writer.write_all(b"alpha").is_ok());
    assert!(writer.write_all(b"beta").is_ok());
    assert!(writer.flush().is_ok());
    assert_eq!(streamed.finalize(), direct.finalize());
}

#[test]
fn writers_match_reference_bytes_and_hashes_on_generated_entries() {
    let previous = reference_hex(&[0x5A; 32]);
    for wire in sample_wire_entries() {
        let entry = wire_to_tape_entry(&wire);
        assert_eq!(
            crate::tape_accounting::entry_bytes(&entry),
            reference_entry_bytes(&wire)
        );
        assert_eq!(
            crate::tape_codec::tape_entry_hash(&previous, &entry),
            reference_entry_hash(&previous, &wire)
        );
    }
}
