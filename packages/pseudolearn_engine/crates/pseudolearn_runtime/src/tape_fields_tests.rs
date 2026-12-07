use crate::tape_fields::{TapeDigest, TapeLabel};
use crate::tape_oracle_tests::{sample_wire_entries, wire_to_tape_entry};
use crate::{EffectTape, ExecutionIdentity, ReplayError, TapeEntry, decode_effect_tape};

#[test]
fn compact_tape_entry_serializes_identically_to_wire_entry_and_round_trips() {
    for wire in sample_wire_entries() {
        let compact = wire_to_tape_entry(&wire);
        let wire_bytes = serde_json::to_vec(&wire).unwrap_or_default();
        let compact_bytes = serde_json::to_vec(&compact).unwrap_or_default();
        assert_eq!(compact_bytes, wire_bytes);
        let decoded: Result<TapeEntry, _> = serde_json::from_slice(&compact_bytes);
        assert!(decoded.is_ok());
        if let Ok(round_trip) = decoded {
            assert_eq!(round_trip, compact);
            let reencoded = serde_json::to_vec(&round_trip).unwrap_or_default();
            assert_eq!(reencoded, wire_bytes);
        }
    }
}

#[test]
fn malformed_digests_stay_as_text_and_fail_validation() {
    let short_digest = "a".repeat(63);
    let uppercase_digest = "A".repeat(64);
    let non_hex_digest = "g".repeat(64);
    for malformed in [&short_digest, &uppercase_digest, &non_hex_digest] {
        let digest = TapeDigest::from_text(malformed);
        assert!(matches!(digest, TapeDigest::Text(_)));
        assert_eq!(digest, malformed.as_str());
    }
    let identity = ExecutionIdentity {
        limits: Default::default(),
        source_digest: "abc".to_owned(),
        package_graph_digest: "none".to_owned(),
        profile: "es".to_owned(),
        seed: 1,
        statement_limit: None,
    };
    let mut tape = EffectTape::new(identity);
    tape.append(TapeEntry {
        effect_seq: 1,
        task_id: 0,
        delivery_seq: None,
        source_node_id: 0,
        capability_kind: TapeLabel::Static("clock"),
        operation: TapeLabel::Static("clock_now"),
        request_digest: TapeDigest::from_text(&short_digest),
        secret_reference: None,
        outcome: TapeLabel::Static("committed"),
        payload_bytes: Vec::new(),
        entry_hash: TapeDigest::from_text(""),
    });
    if let Some(first) = tape.entries.first_mut() {
        first.entry_hash = TapeDigest::from_text(&uppercase_digest);
    }
    let bytes = serde_json::to_vec(&tape).unwrap_or_default();
    assert_eq!(
        decode_effect_tape(&bytes).err(),
        Some(ReplayError::CorruptedTape)
    );
}

#[test]
fn empty_labels_empty_payload_and_delivery_presence_round_trip() {
    let entries = [
        TapeEntry {
            effect_seq: 1,
            task_id: 0,
            delivery_seq: None,
            source_node_id: 0,
            capability_kind: TapeLabel::Static(""),
            operation: TapeLabel::Owned(Box::from("")),
            request_digest: TapeDigest::from_text(""),
            secret_reference: None,
            outcome: TapeLabel::Static("committed"),
            payload_bytes: Vec::new(),
            entry_hash: TapeDigest::from_sha256([0u8; 32]),
        },
        TapeEntry {
            effect_seq: 1,
            task_id: 2,
            delivery_seq: Some(3),
            source_node_id: 4,
            capability_kind: TapeLabel::Static("console"),
            operation: TapeLabel::Static("write"),
            request_digest: TapeDigest::from_sha256([0xab; 32]),
            secret_reference: Some(Box::from("secret:k:v")),
            outcome: TapeLabel::Static("failed"),
            payload_bytes: Vec::new(),
            entry_hash: TapeDigest::from_sha256([0xcd; 32]),
        },
    ];
    for entry in entries {
        let encoded = serde_json::to_vec(&entry).unwrap_or_default();
        let decoded: Result<TapeEntry, _> = serde_json::from_slice(&encoded);
        assert_eq!(decoded.ok().as_ref(), Some(&entry));
    }
}

#[test]
fn compact_tape_entry_stays_within_size_budget() {
    assert!(std::mem::size_of::<TapeEntry>() <= 256);
}
