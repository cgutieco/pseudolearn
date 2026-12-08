#![forbid(unsafe_code)]

use pseudolearn_host::{HostWorker, PhysicalHost};
use serde_json::{Value, json};
use std::path::PathBuf;

fn clock_effect(sequence: u64) -> Value {
    json!({
        "effect_seq": sequence,
        "operation": "clock_now",
        "receiver": null,
        "arguments": [],
        "result_capability": null
    })
}

fn timer_effect(sequence: u64, nanos: i64) -> Value {
    json!({
        "effect_seq": sequence,
        "operation": "timer_wait",
        "receiver": null,
        "arguments": [{"kind": "integer", "value": nanos}],
        "result_capability": null
    })
}

#[test]
fn wait_returns_reply_for_submitted_clock_effect() -> Result<(), String> {
    let mut worker = HostWorker::new(PathBuf::from("."), Vec::new())?;
    worker.submit(&clock_effect(1))?;
    let replies = worker.wait();
    assert_eq!(replies.len(), 1);
    let reply = replies.first().ok_or("missing reply")?;
    assert_eq!(reply.get("effect_seq").and_then(Value::as_u64), Some(1));
    assert_eq!(
        reply.pointer("/result/outcome").and_then(Value::as_str),
        Some("committed")
    );
    Ok(())
}

#[test]
fn wait_returns_empty_immediately_when_nothing_is_pending() -> Result<(), String> {
    let mut worker = HostWorker::new(PathBuf::from("."), Vec::new())?;
    assert!(worker.wait().is_empty());
    Ok(())
}

#[test]
fn wait_collects_independent_timers_and_closed_worker_does_not_block() -> Result<(), String> {
    let mut worker = HostWorker::new(PathBuf::from("."), Vec::new())?;
    worker.submit(&timer_effect(10, 0))?;
    worker.submit(&timer_effect(11, 0))?;
    let mut seen = Vec::new();
    while seen.len() < 2 {
        let batch = worker.wait();
        assert!(!batch.is_empty());
        for reply in batch {
            if let Some(sequence) = reply.get("effect_seq").and_then(Value::as_u64) {
                seen.push(sequence);
            }
        }
    }
    seen.sort_unstable();
    assert_eq!(seen, vec![10, 11]);

    let cancelled = PhysicalHost::new(PathBuf::from("."), Vec::new());
    let flag = cancelled.cancellation();
    flag.store(true, std::sync::atomic::Ordering::SeqCst);
    let mut stopped = HostWorker::from_host(cancelled)?;
    stopped.submit(&clock_effect(20))?;
    assert!(stopped.wait().is_empty());
    Ok(())
}
