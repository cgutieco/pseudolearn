#![cfg(not(feature = "test-host"))]

use pseudolearn_aot_rt::{EffectChannel, EffectInput, EffectOutput};
use serde_json::{Value, json};

fn identity(seed: i64) -> Value {
    json!({"limits":{},"source_digest":"abc","package_graph_digest":"none",
        "profile":"es","seed":seed,"statement_limit":null,})
}

fn standalone_identity() -> Value {
    json!({"limits":{},"source_digest":"","package_graph_digest":"",
        "profile":"","seed":0,"statement_limit":null,})
}

#[test]
fn physical_host_rejects_simulated_host_configuration() -> Result<(), String> {
    let simulated = [
        ("files", json!({})),
        ("http", json!({})),
        ("clock", json!([7])),
        ("faults", json!([])),
    ];
    for (key, value) in simulated {
        let input = json!({"host":{key: value},"identity":identity(1),
            "max_tape_bytes":null,"tape":null})
        .to_string();
        let parsed = EffectInput::parse(input.as_bytes()).ok_or("input rejected")?;
        assert_eq!(
            parsed.into_channel(Vec::new()).err().as_deref(),
            Some("peticion_invalida"),
            "{key}"
        );
    }
    Ok(())
}

#[test]
fn physical_host_reports_a_non_object_configuration_as_an_invalid_request() -> Result<(), String> {
    let input =
        json!({"host":5,"identity":identity(1),"max_tape_bytes":null,"tape":null}).to_string();
    let parsed = EffectInput::parse(input.as_bytes()).ok_or("input rejected")?;
    assert_eq!(
        parsed.into_channel(Vec::new()).err().as_deref(),
        Some("peticion_invalida")
    );
    Ok(())
}

#[test]
fn physical_host_ignores_configuration_while_replaying() -> Result<(), String> {
    let recorded = EffectOutput::from_channel(&EffectChannel::standalone())
        .render()
        .ok_or("render failed")?;
    let tape = serde_json::from_slice::<Value>(&recorded).map_err(|error| error.to_string())?;
    let input = json!({"host":{"clock":[7]},"identity":standalone_identity(),
        "max_tape_bytes":null,"tape":tape.get("tape")})
    .to_string();
    let channel = EffectInput::parse(input.as_bytes())
        .ok_or("input rejected")?
        .into_channel(Vec::new())?;
    assert!(channel.failure().is_none());
    assert_eq!(channel.host_observation().0, 0);
    Ok(())
}
