use pseudolearn_aot_rt::{EffectChannel, EffectInput, EffectOutput};
use serde_json::{Value, json};

fn identity(seed: i64) -> Value {
    json!({"limits":{},"source_digest":"abc","package_graph_digest":"none",
        "profile":"es","seed":seed,"statement_limit":null,})
}

fn input_with_host(host: Value) -> Vec<u8> {
    json!({"host":host,"identity":identity(1),"max_tape_bytes":null,"tape":null})
        .to_string()
        .into_bytes()
}

#[test]
fn secret_only_host_builds_a_channel() -> Result<(), String> {
    let channel = EffectInput::parse(&input_with_host(json!({"secrets":{}})))
        .ok_or("input rejected")?
        .into_channel(Vec::new())?;
    assert_eq!(channel.host_observation().0, 0);
    assert!(channel.failure().is_none());
    Ok(())
}

#[test]
fn non_object_host_is_rejected() -> Result<(), String> {
    let parsed = EffectInput::parse(&input_with_host(json!(5))).ok_or("input rejected")?;
    assert!(parsed.into_channel(Vec::new()).is_err());
    Ok(())
}

#[test]
fn malformed_input_is_rejected() {
    assert!(EffectInput::parse(b"not json").is_none());
    assert!(EffectInput::parse(b"{\"unknown\":1}").is_none());
}

#[test]
fn replay_with_another_identity_is_rejected_before_running() -> Result<(), String> {
    let recorded = EffectOutput::from_channel(&EffectChannel::standalone())
        .render()
        .ok_or("render failed")?;
    let tape = serde_json::from_slice::<Value>(&recorded).map_err(|error| error.to_string())?;
    let input = json!({"host":null,"identity":identity(2),"max_tape_bytes":null,
        "tape":tape.get("tape")})
    .to_string();
    let parsed = EffectInput::parse(input.as_bytes()).ok_or("input rejected")?;
    assert_eq!(
        parsed.into_channel(Vec::new()).err().as_deref(),
        Some("replay_identity_mismatch")
    );
    Ok(())
}

#[test]
fn rejected_output_carries_the_failure_code() -> Result<(), String> {
    let bytes = EffectOutput::rejected("replay_divergence".to_owned())
        .render()
        .ok_or("render failed")?;
    let document: Value = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    assert_eq!(
        document.get("replay_error"),
        Some(&json!("replay_divergence"))
    );
    assert_eq!(document.get("host_calls"), Some(&json!(0)));
    assert_eq!(document.get("exit_code"), None);
    Ok(())
}

#[test]
fn streaming_write_to_matches_render_for_empty_and_rejected_outputs() -> Result<(), String> {
    let channel = EffectChannel::standalone();
    let borrowed = EffectOutput::from_channel(&channel);
    let mut streamed = Vec::new();
    borrowed
        .write_to(&mut streamed)
        .map_err(|error| error.to_string())?;
    assert_eq!(Some(streamed), borrowed.render());

    let rejected = EffectOutput::rejected("options_invalid".to_owned());
    let mut rejected_streamed = Vec::new();
    rejected
        .write_to(&mut rejected_streamed)
        .map_err(|error| error.to_string())?;
    assert_eq!(Some(rejected_streamed), rejected.render());
    Ok(())
}

#[test]
fn write_to_path_returns_false_for_unwritable_directory() {
    let channel = EffectChannel::standalone();
    let output = EffectOutput::from_channel(&channel);
    let missing = std::path::Path::new("/nonexistent-pseudolearn-dir/effects-out.json");
    assert!(!output.write_to_path(missing));
}
