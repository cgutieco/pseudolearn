#![forbid(unsafe_code)]

use pseudolearn_host::{HostError, HostTransports, NetworkPolicy, PhysicalHost};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, atomic::AtomicBool};

fn fake_network(_raw: &Value, _policy: &NetworkPolicy, _cancellation: Arc<AtomicBool>) -> Value {
    json!({"status": "committed", "value": {"kind": "integer", "value": 77}})
}

fn fake_local_zone(_nanos: i64) -> Result<i32, HostError> {
    Ok(-18_000)
}

#[test]
fn complete_host_answers_clock_local_now() {
    let mut host = PhysicalHost::new(PathBuf::from("."), Vec::new());
    let reply = host.perform(&json!({"operation": "clock_local_now", "arguments": []}));
    assert_eq!(
        reply.get("outcome").and_then(Value::as_str),
        Some("committed")
    );
    assert_eq!(
        reply.pointer("/value/kind").and_then(Value::as_str),
        Some("date_time")
    );
}

#[test]
fn missing_transports_answer_interrupted() {
    let mut host = HostTransports::default().into_host(PathBuf::from("."), Vec::new());
    let network = host.perform(&json!({"operation": "network_send", "arguments": []}));
    assert_eq!(
        network.pointer("/value/code").and_then(Value::as_str),
        Some("interrumpido")
    );
    let zone = host.perform(&json!({"operation": "clock_local_now", "arguments": []}));
    assert_eq!(
        zone.pointer("/value/code").and_then(Value::as_str),
        Some("interrumpido")
    );
}

#[test]
fn injected_transports_are_invoked_for_network_and_local_zone() {
    let transports = HostTransports {
        network: Some(fake_network),
        local_zone: Some(fake_local_zone),
    };
    let mut host = transports.into_host(PathBuf::from("."), Vec::new());
    let network = host.perform(&json!({"operation": "network_send", "arguments": []}));
    assert_eq!(
        network.pointer("/value/value").and_then(Value::as_i64),
        Some(77)
    );
    let zone = host.perform(&json!({"operation": "clock_local_now", "arguments": []}));
    assert_eq!(
        zone.pointer("/value/value/offset_seconds")
            .and_then(Value::as_i64),
        Some(-18_000)
    );
}
