use pseudolearn_runtime::{Heap, MemoryError, MemoryOptions};

#[test]
fn stores_json_nodes_and_serializes_the_document_root() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let document = pseudolearn_runtime::json_document::new_json_document(
        &mut heap,
        r#"{"name":"value","items":[1,true]}"#,
        &[],
    )?;
    assert_eq!(
        pseudolearn_runtime::json_document::json_document_text(&heap, document)?,
        r#"{"name":"value","items":[1,true]}"#
    );
    Ok(())
}

#[test]
fn preserves_number_lexemes_and_canonical_string_escaping() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let document = pseudolearn_runtime::json_document::new_json_document(
        &mut heap,
        r#"[-0,1e400,"\u0061"]"#,
        &[],
    )?;
    assert_eq!(
        pseudolearn_runtime::json_document::json_document_text(&heap, document)?,
        r#"[-0,1e400,"a"]"#
    );
    Ok(())
}

#[test]
fn deep_json_documents_round_trip_without_host_recursion() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let depth = 100_000;
    let source = format!("{}0{}", "[".repeat(depth), "]".repeat(depth));
    let document = pseudolearn_runtime::json_document::new_json_document(&mut heap, &source, &[])?;
    assert_eq!(
        pseudolearn_runtime::json_document::json_document_text(&heap, document)?,
        source
    );
    Ok(())
}

#[test]
fn nested_objects_keep_names_order_and_empty_containers() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let source = r#"{"b":{"a":[],"z":{}},"a":[true,false,null,"x\"y",-1.5e3]}"#;
    let document = pseudolearn_runtime::json_document::new_json_document(&mut heap, source, &[])?;
    assert_eq!(
        pseudolearn_runtime::json_document::json_document_text(&heap, document)?,
        source
    );
    Ok(())
}

#[test]
fn spaced_and_scalar_documents_are_flattened_compactly() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    for (source, compact) in [
        (" [ 1 , { \"k\" : 2 } ] ", r#"[1,{"k":2}]"#),
        ("7", "7"),
        ("{}", "{}"),
    ] {
        let document =
            pseudolearn_runtime::json_document::new_json_document(&mut heap, source, &[])?;
        assert_eq!(
            pseudolearn_runtime::json_document::json_document_text(&heap, document)?,
            compact
        );
    }
    Ok(())
}

#[test]
fn malformed_documents_are_rejected_as_internal_inconsistencies() {
    let mut heap = Heap::new(MemoryOptions::default());
    for source in ["", "[", "[1,]", "[1]]", "1 2", "{\"k\"}", "tru", "\"open"] {
        assert_eq!(
            pseudolearn_runtime::json_document::new_json_document(&mut heap, source, &[]),
            Err(MemoryError::Internal),
            "{source}"
        );
    }
}

#[test]
fn child_values_are_views_into_the_same_node_block() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let document = pseudolearn_runtime::json_document::new_json_document(
        &mut heap,
        r#"{"items":[1,{"name":"value"}]}"#,
        &[],
    )?;
    let items = pseudolearn_runtime::json_document::json_field_view(
        &mut heap,
        document,
        "items",
        &[document],
    )?
    .ok_or(MemoryError::Internal)?;
    let element = pseudolearn_runtime::json_document::json_element_view(
        &mut heap,
        items,
        1,
        &[document, items],
    )?
    .ok_or(MemoryError::Internal)?;
    let (document_block, document_node) =
        pseudolearn_runtime::json_document::json_view_parts(&heap, document)?;
    let (element_block, element_node) =
        pseudolearn_runtime::json_document::json_view_parts(&heap, element)?;
    assert_eq!(document_block, element_block);
    assert_ne!(document_node, element_node);
    assert_eq!(
        pseudolearn_runtime::json_document::json_document_text(&heap, element)?,
        r#"{"name":"value"}"#
    );
    Ok(())
}

#[test]
fn a_child_view_keeps_its_node_block_alive_after_collection() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let document = pseudolearn_runtime::json_document::new_json_document(
        &mut heap,
        r#"{"child":[2,3]}"#,
        &[],
    )?;
    let child = pseudolearn_runtime::json_document::json_field_view(
        &mut heap,
        document,
        "child",
        &[document],
    )?
    .ok_or(MemoryError::Internal)?;
    heap.collect(&[child])?;
    assert_eq!(
        pseudolearn_runtime::json_document::json_document_text(&heap, child)?,
        "[2,3]"
    );
    Ok(())
}

#[test]
fn rejects_invalid_document_handles() {
    let heap = Heap::new(MemoryOptions::default());
    assert!(
        pseudolearn_runtime::json_document::json_document_text(
            &heap,
            pseudolearn_runtime::Handle(u32::MAX)
        )
        .is_err()
    );
}
