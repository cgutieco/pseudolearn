use crate::json_build::{with_element, with_field};
use crate::json_query::{
    as_boolean, as_integer, as_real, as_text, element, field, keys, kind, length,
};
use pseudolearn_runtime::{HostValue, MemoryError};

#[test]
fn extracts_kinds_values_and_ordered_keys() {
    assert_eq!(kind("null"), Ok(HostValue::JsonKind(0)));
    assert_eq!(as_integer("-0"), Ok(HostValue::OptionalInteger(Some(0))));
    assert_eq!(
        keys(r#"{"b":1,"a":2}"#),
        Ok(HostValue::TextList(vec!["b".to_owned(), "a".to_owned()]))
    );
}

#[test]
fn returns_absence_for_mismatched_or_unrepresentable_values() {
    assert_eq!(
        as_integer("9223372036854775808"),
        Ok(HostValue::OptionalInteger(None))
    );
    assert_eq!(as_real("1e400"), Ok(HostValue::OptionalReal(None)));
    assert_eq!(field("[]", "x"), Ok(HostValue::OptionalJsonValue(None)));
    assert_eq!(element("{}", 0), Ok(HostValue::OptionalJsonValue(None)));
}

#[test]
fn updates_existing_fields_and_appends_array_elements() {
    assert_eq!(
        with_field(r#"{"a":1,"b":2,"c":3}"#, "b", "9"),
        Ok(HostValue::JsonValue(r#"{"a":1,"b":9,"c":3}"#.to_owned()))
    );
    assert_eq!(
        with_field(r#"{"original":1e400,"target":2}"#, "target", "9"),
        Ok(HostValue::JsonValue(
            r#"{"original":1e400,"target":9}"#.to_owned()
        ))
    );
    assert_eq!(
        with_element("[1]", "2"),
        Ok(HostValue::JsonValue("[1,2]".to_owned()))
    );
    assert_eq!(
        with_element("[1e400]", "0"),
        Ok(HostValue::JsonValue("[1e400,0]".to_owned()))
    );
}

#[test]
fn rejects_container_updates_for_the_wrong_json_kind() {
    assert_eq!(
        with_element("{}", "null"),
        Err(MemoryError::JsonKindMismatch)
    );
    assert_eq!(
        with_field("[]", "x", "null"),
        Err(MemoryError::JsonKindMismatch)
    );
}

fn deep_array(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

fn deep_object(depth: usize) -> String {
    format!("{}7{}", "{\"a\":".repeat(depth), "}".repeat(depth))
}

#[test]
fn queries_values_ten_thousand_levels_deep() {
    let arrays = deep_array(10_000);
    let objects = deep_object(10_000);
    assert_eq!(kind(&arrays), Ok(HostValue::JsonKind(4)));
    assert_eq!(kind(&objects), Ok(HostValue::JsonKind(5)));
    assert_eq!(length(&arrays), Ok(HostValue::Integer(1)));
    assert_eq!(length(&objects), Ok(HostValue::Integer(1)));
    assert_eq!(
        element(&arrays, 0),
        Ok(HostValue::OptionalJsonValue(Some(deep_array(9_999))))
    );
    assert_eq!(
        field(&objects, "a"),
        Ok(HostValue::OptionalJsonValue(Some(deep_object(9_999))))
    );
    assert_eq!(
        keys(&objects),
        Ok(HostValue::TextList(vec!["a".to_owned()]))
    );
    assert_eq!(as_integer(&arrays), Ok(HostValue::OptionalInteger(None)));
    assert_eq!(as_real(&objects), Ok(HostValue::OptionalReal(None)));
    assert_eq!(as_text(&arrays), Ok(HostValue::OptionalText(None)));
    assert_eq!(as_boolean(&objects), Ok(HostValue::OptionalBoolean(None)));
}

#[test]
fn reads_scalars_and_slices_compact_members() {
    assert_eq!(kind("1.5"), Ok(HostValue::JsonKind(2)));
    assert_eq!(kind("\"x\""), Ok(HostValue::JsonKind(3)));
    assert_eq!(kind("false"), Ok(HostValue::JsonKind(1)));
    assert_eq!(
        as_boolean("true"),
        Ok(HostValue::OptionalBoolean(Some(true)))
    );
    assert_eq!(
        as_text("\"\\u00e9\""),
        Ok(HostValue::OptionalText(Some("é".to_owned())))
    );
    assert_eq!(length("\"abc\""), Ok(HostValue::Integer(0)));
    assert_eq!(
        element("[ 1 , {\"b\" : [ 2 ] } ]", 1),
        Ok(HostValue::OptionalJsonValue(Some("{\"b\":[2]}".to_owned())))
    );
    assert_eq!(
        field("{\"a\":\"\\u0041\",\"b\":-0}", "a"),
        Ok(HostValue::OptionalJsonValue(Some("\"A\"".to_owned())))
    );
}

#[test]
fn returns_absence_for_missing_members_and_foreign_receivers() {
    assert_eq!(element("[1]", -1), Ok(HostValue::OptionalJsonValue(None)));
    assert_eq!(element("[1]", 1), Ok(HostValue::OptionalJsonValue(None)));
    assert_eq!(element("[]", 0), Ok(HostValue::OptionalJsonValue(None)));
    assert_eq!(
        field("{\"a\":1}", "b"),
        Ok(HostValue::OptionalJsonValue(None))
    );
    assert_eq!(field("7", "a"), Ok(HostValue::OptionalJsonValue(None)));
    assert_eq!(keys("[1]"), Ok(HostValue::TextList(Vec::new())));
    assert_eq!(length("null"), Ok(HostValue::Integer(0)));
}

#[test]
fn rejects_receivers_that_are_not_json() {
    assert_eq!(kind(""), Err(MemoryError::Internal));
    assert_eq!(kind("x"), Err(MemoryError::Internal));
    assert_eq!(length("[1"), Err(MemoryError::Internal));
}
