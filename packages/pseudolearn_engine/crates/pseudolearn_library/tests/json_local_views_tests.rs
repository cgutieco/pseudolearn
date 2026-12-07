use pseudolearn_library::{LocalJsonViewCall, is_local_json_view, local_json_view};
use pseudolearn_runtime::{
    EFFECT_OPERATIONS, EffectOperation, EffectValueKind, Handle, Heap, MemoryError, MemoryOptions,
    effect_operation, json_document, new_text,
};

struct ViewFixture {
    heap: Heap,
    object: Handle,
    array: Handle,
    name: Handle,
}

fn view_fixture() -> Result<ViewFixture, MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let object = json_document::new_json_document(&mut heap, r#"{"name":"value"}"#, &[])?;
    let array = json_document::new_json_document(&mut heap, "[7,8]", &[object])?;
    let name = new_text(&mut heap, "name", false, &[object, array])?;
    Ok(ViewFixture {
        heap,
        object,
        array,
        name,
    })
}

fn answer(
    fixture: &mut ViewFixture,
    operation: &EffectOperation,
) -> Result<Option<u64>, MemoryError> {
    let (receiver, arguments) = match operation.identity {
        "json_field" => (fixture.object, vec![u64::from(fixture.name.0)]),
        "json_element" => (fixture.array, vec![0]),
        _ => (fixture.object, Vec::new()),
    };
    let roots = [fixture.object, fixture.array, fixture.name];
    let call = LocalJsonViewCall::new(receiver, operation, &arguments, &roots);
    local_json_view(&mut fixture.heap, call)
}

fn known_operation(identity: &str) -> Result<&'static EffectOperation, MemoryError> {
    effect_operation(identity).ok_or(MemoryError::Internal)
}

#[test]
fn only_element_and_field_are_local_json_views_within_the_json_family() {
    let json_operations: Vec<&EffectOperation> = EFFECT_OPERATIONS
        .iter()
        .filter(|operation| operation.family == "json")
        .collect();
    assert!(json_operations.len() > 2);
    for operation in &json_operations {
        let expected = matches!(operation.identity, "json_element" | "json_field");
        assert_eq!(
            is_local_json_view(operation),
            expected,
            "{}",
            operation.identity
        );
    }
    let local_count = json_operations
        .iter()
        .filter(|operation| is_local_json_view(operation))
        .count();
    assert_eq!(local_count, 2);
}

#[test]
fn operations_outside_the_json_family_are_never_local_json_views() {
    let foreign: Vec<&EffectOperation> = EFFECT_OPERATIONS
        .iter()
        .filter(|operation| operation.family != "json")
        .collect();
    assert!(!foreign.is_empty());
    assert!(
        foreign
            .iter()
            .all(|operation| !is_local_json_view(operation))
    );
}

#[test]
fn local_json_view_answers_exactly_the_operations_the_predicate_accepts() -> Result<(), MemoryError>
{
    let mut fixture = view_fixture()?;
    for operation in EFFECT_OPERATIONS {
        let answered = answer(&mut fixture, operation)?;
        assert_eq!(
            answered.is_some(),
            is_local_json_view(operation),
            "{}",
            operation.identity
        );
    }
    Ok(())
}

#[test]
fn local_views_resolve_the_requested_child() -> Result<(), MemoryError> {
    let mut fixture = view_fixture()?;
    let element = answer(&mut fixture, known_operation("json_element")?)?;
    let element = Handle(u32::try_from(element.unwrap_or(0)).map_err(|_| MemoryError::Internal)?);
    assert_eq!(
        json_document::json_document_text(&fixture.heap, element)?,
        "7"
    );
    let field = answer(&mut fixture, known_operation("json_field")?)?;
    let field = Handle(u32::try_from(field.unwrap_or(0)).map_err(|_| MemoryError::Internal)?);
    assert_eq!(
        json_document::json_document_text(&fixture.heap, field)?,
        "\"value\""
    );
    Ok(())
}

#[test]
fn a_json_view_identity_with_another_result_kind_is_not_local() -> Result<(), MemoryError> {
    let mut fixture = view_fixture()?;
    let element = known_operation("json_element")?;
    let retyped = EffectOperation {
        result: EffectValueKind::JsonValue,
        ..*element
    };
    assert!(!is_local_json_view(&retyped));
    assert_eq!(answer(&mut fixture, &retyped)?, None);
    Ok(())
}

#[test]
fn a_json_view_identity_without_a_json_receiver_or_family_is_not_local() -> Result<(), MemoryError>
{
    let field = known_operation("json_field")?;
    let detached = EffectOperation {
        receiver: None,
        ..*field
    };
    let renamed = EffectOperation {
        family: "text",
        ..*field
    };
    let mistyped_receiver = EffectOperation {
        receiver: Some(EffectValueKind::Text),
        ..*field
    };
    assert!(!is_local_json_view(&detached));
    assert!(!is_local_json_view(&renamed));
    assert!(!is_local_json_view(&mistyped_receiver));
    Ok(())
}

#[test]
fn a_local_view_with_a_malformed_argument_list_is_an_internal_error() -> Result<(), MemoryError> {
    let mut fixture = view_fixture()?;
    let element = known_operation("json_element")?;
    let roots = [fixture.array];
    let missing = LocalJsonViewCall::new(fixture.array, element, &[], &roots);
    assert_eq!(
        local_json_view(&mut fixture.heap, missing),
        Err(MemoryError::Internal)
    );
    let field = known_operation("json_field")?;
    let oversized = [u64::from(u32::MAX).saturating_add(1)];
    let out_of_range = LocalJsonViewCall::new(fixture.object, field, &oversized, &roots);
    assert_eq!(
        local_json_view(&mut fixture.heap, out_of_range),
        Err(MemoryError::Internal)
    );
    Ok(())
}

#[test]
fn an_element_view_outside_the_array_answers_absence() -> Result<(), MemoryError> {
    let mut fixture = view_fixture()?;
    let element = known_operation("json_element")?;
    let roots = [fixture.array];
    let beyond = [2];
    let call = LocalJsonViewCall::new(fixture.array, element, &beyond, &roots);
    assert_eq!(local_json_view(&mut fixture.heap, call)?, Some(0));
    let negative = [u64::MAX];
    let call = LocalJsonViewCall::new(fixture.array, element, &negative, &roots);
    assert_eq!(local_json_view(&mut fixture.heap, call)?, Some(0));
    Ok(())
}
