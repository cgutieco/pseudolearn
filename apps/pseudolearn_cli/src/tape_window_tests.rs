use super::TapeWindow;
use serde_json::{Value, json};

fn window_response(from: usize, entries: &[Value], status: &str, policy: &Value) -> Value {
    json!({
        "effect_tape_from": from,
        "effect_tape": {
            "format": "pseudolearn-tape-v1",
            "identity": {"seed": 7},
            "status": status,
            "entries": entries,
            "policy": policy
        }
    })
}

#[test]
fn three_windows_reconstruct_full_tape_and_preserve_key_order() {
    let mut window = TapeWindow::new();
    let policy = json!({"max_bytes": 1024});
    assert_eq!(window.request_start(), 0);
    let mut first = window_response(0, &[json!({"seq": 1}), json!({"seq": 2})], "open", &policy);
    assert!(window.absorb(&mut first).is_ok());
    assert_eq!(window.request_start(), 2);

    let mut second = window_response(2, &[json!({"seq": 3})], "open", &policy);
    assert!(window.absorb(&mut second).is_ok());
    assert_eq!(window.request_start(), 3);

    let mut third = window_response(3, &[json!({"seq": 4})], "complete", &policy);
    assert!(window.absorb(&mut third).is_ok());
    window.splice(&mut third);

    assert!(third.get("effect_tape_from").is_none());
    assert_eq!(
        third.pointer("/effect_tape/entries"),
        Some(&json!([{"seq": 1}, {"seq": 2}, {"seq": 3}, {"seq": 4}]))
    );
    let keys: Vec<&str> = third
        .get("effect_tape")
        .and_then(Value::as_object)
        .map(|fields| fields.keys().map(String::as_str).collect())
        .unwrap_or_default();
    assert_eq!(keys, ["format", "identity", "status", "entries", "policy"]);
}

#[test]
fn truncates_replaced_provisional_entries_and_ignores_missing_tape() {
    let mut window = TapeWindow::new();
    let policy = json!({"max_bytes": 1024});
    let mut first = window_response(
        0,
        &[
            json!({"seq": 1}),
            json!({"seq": 2, "status": "provisional"}),
        ],
        "open",
        &policy,
    );
    assert!(window.absorb(&mut first).is_ok());
    assert_eq!(window.request_start(), 2);

    let mut second = window_response(
        1,
        &[json!({"seq": 2, "status": "committed"}), json!({"seq": 3})],
        "non_reproducible_truncated",
        &json!({"max_bytes": 1024, "truncated": true}),
    );
    assert!(window.absorb(&mut second).is_ok());

    let mut error_response = json!({"error": "failed"});
    assert!(window.absorb(&mut error_response).is_ok());

    window.splice(&mut second);
    assert_eq!(
        second.pointer("/effect_tape/entries"),
        Some(&json!([{"seq": 1}, {"seq": 2, "status": "committed"}, {"seq": 3}]))
    );
    assert_eq!(
        second
            .pointer("/effect_tape/status")
            .and_then(Value::as_str),
        Some("non_reproducible_truncated")
    );
    assert_eq!(
        second
            .pointer("/effect_tape/policy/truncated")
            .and_then(Value::as_bool),
        Some(true)
    );
}

#[test]
fn handles_empty_and_single_response_tapes() {
    let mut empty_window = TapeWindow::new();
    let mut empty_response = window_response(0, &[], "complete", &json!({}));
    assert!(empty_window.absorb(&mut empty_response).is_ok());
    empty_window.splice(&mut empty_response);
    assert_eq!(
        empty_response.pointer("/effect_tape/entries"),
        Some(&json!([]))
    );

    let mut single_window = TapeWindow::new();
    let mut single = window_response(0, &[json!({"seq": 1})], "complete", &json!({}));
    assert!(single_window.absorb(&mut single).is_ok());
    single_window.splice(&mut single);
    assert_eq!(
        single.pointer("/effect_tape/entries"),
        Some(&json!([{"seq": 1}]))
    );
}
