use crate::json_build::{with_element, with_field};
use pseudolearn_runtime::{HostValue, MemoryError};

fn deep_array(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

#[test]
fn appends_to_receivers_and_elements_deeper_than_any_internal_limit() {
    let deep = deep_array(10_000);
    let expected = format!("[{deep}]");
    assert_eq!(
        with_element("[]", &deep),
        Ok(HostValue::JsonValue(expected))
    );
    let appended = format!("[{},0]", deep_array(9_999));
    assert_eq!(with_element(&deep, "0"), Ok(HostValue::JsonValue(appended)));
}

#[test]
fn replaces_and_adds_fields_on_deep_objects() {
    let deep = format!("{}0{}", "{\"a\":".repeat(5_000), "}".repeat(5_000));
    let replaced = format!("{{\"a\":{}}}", deep_array(3));
    assert_eq!(
        with_field(&deep, "a", &deep_array(3)),
        Ok(HostValue::JsonValue(replaced))
    );
    let added = with_field(&deep, "b", "true");
    assert!(matches!(added, Ok(HostValue::JsonValue(text)) if text.ends_with(",\"b\":true}")));
}

#[test]
fn rejects_receivers_of_the_wrong_kind() {
    for receiver in ["{}", "1", "\"[\"", "null"] {
        assert_eq!(
            with_element(receiver, "0"),
            Err(MemoryError::JsonKindMismatch)
        );
    }
    for receiver in ["[]", "true", "\"{\""] {
        assert_eq!(
            with_field(receiver, "x", "0"),
            Err(MemoryError::JsonKindMismatch)
        );
    }
}
