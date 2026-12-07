use crate::{EffectTape, ExecutionIdentity, ReproducibilityStatus, TapeEntry};
use std::collections::BTreeMap;

fn identity() -> ExecutionIdentity {
    ExecutionIdentity {
        limits: BTreeMap::new(),
        source_digest: String::new(),
        package_graph_digest: String::new(),
        profile: "en".to_owned(),
        seed: 0,
        statement_limit: None,
    }
}

#[test]
fn abandoned_network_send_marks_external_state_uncertain() {
    let mut tape = EffectTape::new(identity());
    tape.append(TapeEntry {
        effect_seq: 1,
        task_id: 1,
        delivery_seq: None,
        source_node_id: 1,
        capability_kind: "network".into(),
        operation: "network_send".into(),
        request_digest: "request".into(),
        secret_reference: None,
        outcome: "abandoned".into(),
        payload_bytes: Vec::new(),
        entry_hash: "".into(),
    });
    assert_eq!(tape.status, ReproducibilityStatus::UncertainExternalState);
}
