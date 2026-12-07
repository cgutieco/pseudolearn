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

extern "C" fn request_clock_entry(context: *mut pseudolearn_aot_rt::AotRuntimeContext) {
    let Some(operation_index) = pseudolearn_aot_rt::effect_operation_index("request_clock") else {
        return;
    };
    let mut words = [0u64; 8];
    let _ = pseudolearn_aot_rt::rt_aot_effect_call(context, 0, operation_index, words.as_mut_ptr());
}

#[test]
fn cancellation_before_next_effect_keeps_requested_entry_on_tape() -> Result<(), String> {
    let input = json!({
        "host": {"cancel_on_awaiting_effect": 1},
        "identity": identity(1),
        "max_tape_bytes": null,
        "tape": null
    })
    .to_string();
    let channel = EffectInput::parse(input.as_bytes())
        .ok_or("input rejected")?
        .into_channel(Vec::new())?;
    let metadata = pseudolearn_aot_rt::ExecutableMetadata {
        settings: pseudolearn_aot_rt::ExecutableSettings {
            source_name: "test.pseudo".to_owned(),
            locale: "es".to_owned(),
            forced_collection: false,
            limits: pseudolearn_aot_rt::AotLimits::default(),
            boolean_words: pseudolearn_aot_rt::BooleanWords {
                truth: "verdadero".to_owned(),
                falsity: "falso".to_owned(),
            },
            site_boolean_words: Vec::new(),
            error_template: String::new(),
            warning_template: String::new(),
            information_template: String::new(),
            exhausted_template: String::new(),
            source_names: Vec::new(),
        },
        sites: vec![pseudolearn_aot_rt::FaultSite {
            lexeme: String::new(),
            code: pseudolearn_aot_rt::DiagnosticCode::InternalFault,
            range: pseudolearn_aot_rt::SourceRange {
                source_id: 0,
                start_line: 1,
                start_column: 1,
                end_line: 1,
                end_column: 2,
            },
        }],
        classes: Vec::new(),
    };
    let (code, finished) = pseudolearn_aot_rt::run_executable_with_effects(
        metadata,
        request_clock_entry,
        pseudolearn_aot_rt::ProcessStreams {
            input: Box::new(std::io::Cursor::new(Vec::new())),
            output: Box::new(Vec::new()),
            errors: Box::new(Vec::new()),
        },
        channel,
    );
    assert_eq!(code, pseudolearn_aot_rt::EXIT_LIMIT);
    let entries = finished.session().tape().entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries.first().map(|entry| entry.outcome.as_str()),
        Some("requested")
    );
    Ok(())
}
