use pseudolearn_diagnostics::{Diagnostic, DiagnosticClass, DiagnosticCode};
use pseudolearn_source::Span;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

const EXPORT_TEXT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../pseudolearn_spec/specifications/export.json"
));

fn catalog() -> Map<String, Value> {
    let parsed: Value = serde_json::from_str(EXPORT_TEXT).unwrap_or(Value::Null);
    parsed
        .pointer("/resources/diagnostics")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn every_catalog_code_reports_its_catalog_class() {
    let entries = catalog();
    assert!(!entries.is_empty());
    for (name, entry) in &entries {
        let code = DiagnosticCode::from_name(name);
        assert!(code.is_some(), "{name}");
        let Some(code) = code else { continue };
        let expected = entry.get("clase").and_then(Value::as_str);
        assert_eq!(Some(code.default_class().as_str()), expected, "{name}");
        assert_eq!(
            Diagnostic::new(code, Span::empty()).class,
            code.default_class()
        );
    }
}

#[test]
fn resource_exhaustion_is_a_runtime_diagnostic() {
    let exhausted = DiagnosticCode::ExecutionResourcesExhausted.default_class();
    assert_eq!(exhausted, DiagnosticClass::Runtime);
    assert_eq!(exhausted.as_str(), "runtime");
    let fault = DiagnosticCode::InternalFault.default_class();
    assert_eq!(fault, DiagnosticClass::Internal);
    assert_eq!(fault.as_str(), "internal");
}

#[test]
fn retired_resource_limit_name_is_not_a_code() {
    assert!(DiagnosticCode::from_name("resourceLimit").is_none());
    let classes: BTreeSet<&str> = catalog()
        .keys()
        .filter_map(|name| DiagnosticCode::from_name(name))
        .map(|code| code.default_class().as_str())
        .collect();
    let expected = BTreeSet::from(["internal", "lexical", "runtime", "semantic", "syntax"]);
    assert_eq!(classes, expected);
    assert!(!classes.contains("resource"));
}
