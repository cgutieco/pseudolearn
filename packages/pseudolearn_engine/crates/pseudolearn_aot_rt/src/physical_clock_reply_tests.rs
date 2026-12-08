use crate::physical_clock_reply::{clock_local_reply_at, typed_reply};
use pseudolearn_host::PhysicalHost;
use pseudolearn_runtime::{DateTimeValue, HostFailure, HostReply, HostValue};
use serde_json::json;
use std::sync::atomic::Ordering;

fn sample_host() -> PhysicalHost {
    PhysicalHost::new(std::env::temp_dir(), Vec::new())
}

fn json_route_reply(host: &mut PhysicalHost, operation: &str) -> Option<HostReply> {
    let raw = json!({
        "effect_seq": 1,
        "operation": operation,
        "arguments": [],
        "receiver": null,
        "result_capability": null
    });
    serde_json::from_value(host.perform(&raw)).ok()
}

#[test]
fn clock_now_typed_and_json_routes_return_same_variant_and_kind() {
    let mut host = sample_host();
    let typed = typed_reply(&host, "clock_now");
    let json_reply = json_route_reply(&mut host, "clock_now");
    assert!(matches!(typed, Some(HostReply::Committed(HostValue::Integer(nanos))) if nanos > 0));
    assert!(matches!(
        json_reply,
        Some(HostReply::Committed(HostValue::Integer(nanos))) if nanos > 0
    ));
}

#[test]
fn cancelled_host_produces_identical_interrupted_failure_on_both_routes() {
    let mut host = sample_host();
    host.cancellation().store(true, Ordering::SeqCst);
    let expected = HostReply::Failed(HostFailure {
        code: "interrumpido".to_owned(),
        uncertain: false,
    });
    for operation in ["clock_now", "clock_local_now"] {
        assert_eq!(typed_reply(&host, operation), Some(expected.clone()));
        assert_eq!(
            json_route_reply(&mut host, operation),
            Some(expected.clone())
        );
    }
}

#[test]
fn unrecognized_operation_returns_none_to_fall_back_to_json_route() {
    let host = sample_host();
    assert_eq!(typed_reply(&host, "arguments_values"), None);
    assert_eq!(typed_reply(&host, "file_read_text"), None);
}

#[test]
fn clock_local_now_offset_matches_json_route_at_same_instant() {
    let mut host = sample_host();
    let json_reply = json_route_reply(&mut host, "clock_local_now");
    let Some(HostReply::Committed(HostValue::DateTime(DateTimeValue {
        nanos,
        offset_seconds,
    }))) = json_reply
    else {
        assert!(json_reply.is_some());
        return;
    };
    let typed = clock_local_reply_at(nanos, Some(pseudolearn_host::local_offset_seconds));
    assert_eq!(
        typed,
        HostReply::Committed(HostValue::DateTime(DateTimeValue {
            nanos,
            offset_seconds,
        }))
    );
    assert_eq!(
        clock_local_reply_at(nanos, None),
        HostReply::Failed(HostFailure {
            code: "interrumpido".to_owned(),
            uncertain: false,
        })
    );
}
