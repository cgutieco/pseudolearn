#![cfg(feature = "test-host")]

use pseudolearn_aot_rt::EffectInput;
use serde_json::{Value, json};

fn identity(seed: i64) -> Value {
    json!({"limits":{},"source_digest":"abc","package_graph_digest":"none",
        "profile":"es","seed":seed,"statement_limit":null,})
}

fn live_input() -> Vec<u8> {
    json!({"host":{"clock":[7]},"identity":identity(1),
        "max_tape_bytes":null,"tape":null})
    .to_string()
    .into_bytes()
}

#[test]
fn live_input_builds_a_channel_with_configured_host() -> Result<(), String> {
    let channel = EffectInput::parse(&live_input())
        .ok_or("input rejected")?
        .into_channel(Vec::new())?;
    assert_eq!(channel.host_observation().0, 0);
    assert!(channel.failure().is_none());
    Ok(())
}

#[test]
fn retired_host_authority_configuration_is_rejected() -> Result<(), String> {
    let input = json!({"host":{"permissions":[]},"identity":identity(1),
        "max_tape_bytes":null,"tape":null})
    .to_string();
    let parsed = EffectInput::parse(input.as_bytes()).ok_or("input rejected")?;
    assert!(parsed.into_channel(Vec::new()).is_err());
    Ok(())
}

#[test]
fn memory_host_reports_a_non_object_configuration_as_an_invalid_path() -> Result<(), String> {
    let input =
        json!({"host":5,"identity":identity(1),"max_tape_bytes":null,"tape":null}).to_string();
    let parsed = EffectInput::parse(input.as_bytes()).ok_or("input rejected")?;
    assert_eq!(
        parsed.into_channel(Vec::new()).err().as_deref(),
        Some("ruta_invalida")
    );
    Ok(())
}
