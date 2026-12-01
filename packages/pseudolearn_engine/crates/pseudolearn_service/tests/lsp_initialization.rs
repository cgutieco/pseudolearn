use pseudolearn_service::LspServer;
use serde_json::{Value, json};

const SPANISH_MESSAGE: &str = "Se esperaba una expresión";
const ENGLISH_MESSAGE: &str = "Expected an expression";

fn server_with(initialize_parameters: Value) -> LspServer {
    let mut server = LspServer::new();
    server.handle_message(&json!({
        "jsonrpc":"2.0","id":1,"method":"initialize","params":initialize_parameters
    }));
    server
}

fn first_diagnostic_message(server: &mut LspServer) -> Option<String> {
    let answer = server.handle_message(&json!({
        "jsonrpc":"2.0","method":"textDocument/didOpen",
        "params":{"textDocument":{
            "uri":"file:///initialization.pseudo","languageId":"pseudolearn","version":1,
            "text":"Algoritmo Principal\n  Definir x Como Entero <- ;\nFinAlgoritmo\n"
        }}
    }));
    answer
        .first()?
        .pointer("/params/diagnostics/0/message")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn message_for(initialize_parameters: Value) -> Option<String> {
    first_diagnostic_message(&mut server_with(initialize_parameters))
}

#[test]
fn the_explicit_interface_language_wins_over_the_editor_locale() {
    let message = message_for(json!({"locale":"en","initializationOptions":{"locale":"es"}}));
    assert_eq!(message.as_deref(), Some(SPANISH_MESSAGE));
}

#[test]
fn the_explicit_english_interface_language_wins_over_a_spanish_editor() {
    let message = message_for(json!({"locale":"es","initializationOptions":{"locale":"en"}}));
    assert_eq!(message.as_deref(), Some(ENGLISH_MESSAGE));
}

#[test]
fn the_editor_locale_applies_when_no_interface_language_is_configured() {
    let message = message_for(json!({"locale":"en","initializationOptions":{"profile":"es"}}));
    assert_eq!(message.as_deref(), Some(ENGLISH_MESSAGE));
}

#[test]
fn a_regional_editor_locale_is_normalized_by_its_language() {
    let message = message_for(json!({"locale":"en-GB"}));
    assert_eq!(message.as_deref(), Some(ENGLISH_MESSAGE));
}

#[test]
fn without_any_locale_diagnostics_default_to_spanish() {
    let message = message_for(json!({"capabilities":{}}));
    assert_eq!(message.as_deref(), Some(SPANISH_MESSAGE));
}

#[test]
fn an_empty_interface_language_is_chosen_and_normalized_to_spanish() {
    let message = message_for(json!({"locale":"en","initializationOptions":{"locale":""}}));
    assert_eq!(message.as_deref(), Some(SPANISH_MESSAGE));
}

#[test]
fn an_unknown_interface_language_is_chosen_and_normalized_to_spanish() {
    let message = message_for(json!({"locale":"en","initializationOptions":{"locale":"fr"}}));
    assert_eq!(message.as_deref(), Some(SPANISH_MESSAGE));
}

#[test]
fn a_non_text_interface_language_is_ignored_in_favor_of_the_editor_locale() {
    let message = message_for(json!({"locale":"en","initializationOptions":{"locale":7}}));
    assert_eq!(message.as_deref(), Some(ENGLISH_MESSAGE));
}

#[test]
fn a_non_text_editor_locale_without_interface_language_falls_back_to_spanish() {
    let message = message_for(json!({"locale":null}));
    assert_eq!(message.as_deref(), Some(SPANISH_MESSAGE));
}
