use crate::TapeEntry;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WireTapeEntry {
    pub effect_seq: u64,
    pub task_id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery_seq: Option<u64>,
    pub source_node_id: u32,
    pub capability_kind: String,
    pub operation: String,
    pub request_digest: String,
    pub secret_reference: Option<String>,
    pub outcome: String,
    pub payload_bytes: Vec<u8>,
    pub entry_hash: String,
}

pub(crate) fn reference_entry_bytes(entry: &WireTapeEntry) -> usize {
    serde_json::to_vec(entry).map_or(usize::MAX, |bytes| bytes.len())
}

pub(crate) fn reference_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|octet| format!("{octet:02x}")).collect()
}

pub(crate) fn reference_entry_hash(previous: &str, entry: &WireTapeEntry) -> String {
    let mut digest = Sha256::new();
    digest.update(previous.as_bytes());
    let fields = (
        &entry.effect_seq,
        &entry.task_id,
        &entry.source_node_id,
        &entry.capability_kind,
        &entry.operation,
        &entry.request_digest,
        &entry.secret_reference,
        &entry.outcome,
        &entry.payload_bytes,
    );
    if let Ok(bytes) = serde_json::to_vec(&fields) {
        digest.update(bytes);
    }
    if let Some(delivery) = entry.delivery_seq {
        digest.update(delivery.to_be_bytes());
    }
    reference_hex(&digest.finalize())
}

pub(crate) fn wire_to_tape_entry(wire: &WireTapeEntry) -> TapeEntry {
    TapeEntry {
        effect_seq: wire.effect_seq,
        task_id: wire.task_id,
        delivery_seq: wire.delivery_seq,
        source_node_id: wire.source_node_id,
        capability_kind: crate::TapeLabel::from(wire.capability_kind.clone()),
        operation: crate::TapeLabel::from(wire.operation.clone()),
        request_digest: crate::TapeDigest::from(wire.request_digest.clone()),
        secret_reference: wire
            .secret_reference
            .as_ref()
            .map(|text| text.clone().into_boxed_str()),
        outcome: crate::TapeLabel::from(wire.outcome.clone()),
        payload_bytes: wire.payload_bytes.clone(),
        entry_hash: crate::TapeDigest::from(wire.entry_hash.clone()),
    }
}

struct SeededGenerator {
    state: u64,
}

impl SeededGenerator {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_word(&mut self) -> u64 {
        let mixed = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.state = mixed;
        mixed
    }

    fn next_bytes(&mut self, count: usize) -> Vec<u8> {
        let mut output = Vec::with_capacity(count);
        for _ in 0..count {
            let word = self.next_word();
            let shifted = word.checked_shr(56).unwrap_or(0);
            output.push(u8::try_from(shifted).unwrap_or(0));
        }
        output
    }

    fn pick<'choices, Choice>(&mut self, choices: &'choices [Choice]) -> Option<&'choices Choice> {
        let count = u64::try_from(choices.len()).ok()?;
        let slot = self.next_word().checked_rem(count)?;
        let offset = usize::try_from(slot).ok()?;
        choices.get(offset)
    }
}

fn control_characters() -> String {
    let mut text = String::new();
    for code in 0u8..=0x1f {
        text.push(char::from(code));
    }
    text.push_str("\"\\/\n\r\tñáéíóú🚀");
    text
}

fn sample_strings() -> Vec<String> {
    vec![
        String::new(),
        "clock_now".to_owned(),
        "console".to_owned(),
        "a\"b\\c".to_owned(),
        control_characters(),
        "árbol-日本語-✓".to_owned(),
        "x".repeat(128),
    ]
}

fn build_sample_entry(
    generator: &mut SeededGenerator,
    strings: &[String],
    sequence: u64,
    delivery: Option<u64>,
) -> WireTapeEntry {
    let capabilities = ["clock", "console", "filesystem", "network", "environment"];
    let outcomes = ["committed", "failed", "uncertain", "abandoned", "requested"];
    let payload_sizes = [0usize, 1, 17, 78, 512];
    let capability = generator.pick(&capabilities).copied().unwrap_or("clock");
    let operation = generator.pick(strings).cloned().unwrap_or_default();
    let outcome = generator.pick(&outcomes).copied().unwrap_or("committed");
    let secret_reference = sample_secret_reference(generator);
    let payload_size = generator.pick(&payload_sizes).copied().unwrap_or(0);
    WireTapeEntry {
        effect_seq: sequence,
        task_id: generator.next_word().checked_rem(4).unwrap_or(0),
        delivery_seq: delivery,
        source_node_id: u32::try_from(generator.next_word().checked_rem(1024).unwrap_or(0))
            .unwrap_or(0),
        capability_kind: capability.to_owned(),
        operation,
        request_digest: reference_hex(&generator.next_bytes(32)),
        secret_reference,
        outcome: outcome.to_owned(),
        payload_bytes: generator.next_bytes(payload_size),
        entry_hash: reference_hex(&generator.next_bytes(32)),
    }
}

fn sample_secret_reference(generator: &mut SeededGenerator) -> Option<String> {
    if generator.next_word().checked_rem(3) != Some(0) {
        return None;
    }
    let secret_bytes = generator.next_bytes(32);
    Some(format!("secret:k1:{}", reference_hex(&secret_bytes)))
}

pub(crate) fn sample_wire_entries() -> Vec<WireTapeEntry> {
    let mut generator = SeededGenerator::new(0x5EED_CAFE_1234_5678);
    let strings = sample_strings();
    let sequences = [0u64, 1, 2, 7, 1024, u64::MAX];
    let deliveries = [None, Some(0), Some(1), Some(u64::MAX)];
    let mut entries = Vec::new();
    for sequence in sequences {
        for delivery in deliveries {
            entries.push(build_sample_entry(
                &mut generator,
                &strings,
                sequence,
                delivery,
            ));
        }
    }
    entries
}

#[test]
fn oracle_matches_current_tape_codec_and_accounting() {
    let previous = reference_hex(&[0xAB; 32]);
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
