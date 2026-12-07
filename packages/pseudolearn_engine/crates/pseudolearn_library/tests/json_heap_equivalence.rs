mod json_documents;

use pseudolearn_library::{
    LocalJsonBuildCall, LocalOperationRequest, local_json_build, local_json_query, local_operation,
};
use pseudolearn_runtime::{
    CollectionPolicy, DEFAULT_JSON_DEPTH, EffectOperation, Handle, Heap, HostReply, HostValue,
    MemoryError, MemoryOptions, decode_host_value, effect_operation, host_reply_words,
    json_document, new_text, text_content,
};

fn known_operation(identity: &str) -> Result<&'static EffectOperation, MemoryError> {
    effect_operation(identity).ok_or(MemoryError::Internal)
}

fn reference_route(
    heap: &mut Heap,
    receiver: Handle,
    operation: &EffectOperation,
    words: (&[u64], &[Handle], u32),
) -> Result<Vec<u64>, MemoryError> {
    let (argument_words, roots, result_class) = words;
    if let Some(reply) = reference_json_build(heap, receiver, operation, argument_words)? {
        return host_reply_words(
            heap,
            &HostReply::Committed(reply),
            (operation, result_class),
            roots,
        );
    }
    let arguments = operation
        .parameters
        .iter()
        .zip(argument_words)
        .map(|(kind, word)| decode_host_value(heap, *kind, *word))
        .collect::<Result<Vec<HostValue>, MemoryError>>()?;
    let request = LocalOperationRequest {
        heap,
        receiver,
        operation,
        arguments: &arguments,
        maximum_json_depth: DEFAULT_JSON_DEPTH,
    };
    let value = local_operation(request)?.ok_or(MemoryError::Internal)?;
    host_reply_words(
        heap,
        &HostReply::Committed(value),
        (operation, result_class),
        roots,
    )
}

fn reference_json_build(
    heap: &Heap,
    receiver: Handle,
    operation: &EffectOperation,
    arguments: &[u64],
) -> Result<Option<HostValue>, MemoryError> {
    match operation.identity {
        "json_null" => Ok(Some(HostValue::JsonValue("null".to_owned()))),
        "json_array" => Ok(Some(HostValue::JsonValue("[]".to_owned()))),
        "json_object" => Ok(Some(HostValue::JsonValue("{}".to_owned()))),
        "json_boolean" => {
            let [flag] = arguments else {
                return Err(MemoryError::Internal);
            };
            let text = if *flag != 0 { "true" } else { "false" };
            Ok(Some(HostValue::JsonValue(text.to_owned())))
        }
        "json_integer" => {
            let [word] = arguments else {
                return Err(MemoryError::Internal);
            };
            let signed = i64::from_ne_bytes(word.to_ne_bytes());
            Ok(Some(HostValue::JsonValue(signed.to_string())))
        }
        "json_real" => {
            let [bits] = arguments else {
                return Err(MemoryError::Internal);
            };
            let number =
                serde_json::Number::from_f64(f64::from_bits(*bits)).ok_or(MemoryError::Internal)?;
            let encoded = serde_json::to_string(&number).map_err(|_| MemoryError::Internal)?;
            Ok(Some(HostValue::JsonValue(encoded)))
        }
        "json_string" => {
            let [word] = arguments else {
                return Err(MemoryError::Internal);
            };
            let handle = Handle(u32::try_from(*word).map_err(|_| MemoryError::Internal)?);
            let encoded = serde_json::to_string(text_content(heap, handle)?)
                .map_err(|_| MemoryError::Internal)?;
            Ok(Some(HostValue::JsonValue(encoded)))
        }
        "json_text" => {
            let [word] = arguments else {
                return Err(MemoryError::Internal);
            };
            let handle = Handle(u32::try_from(*word).map_err(|_| MemoryError::Internal)?);
            Ok(Some(HostValue::Text(json_document::json_document_text(
                heap, handle,
            )?)))
        }
        "json_with_field" => reference_with_field(heap, receiver, arguments).map(Some),
        "json_with_element" => reference_with_element(heap, receiver, arguments).map(Some),
        _ => Ok(None),
    }
}

fn reference_with_field(
    heap: &Heap,
    receiver: Handle,
    arguments: &[u64],
) -> Result<HostValue, MemoryError> {
    let [name_word, value_word] = arguments else {
        return Err(MemoryError::Internal);
    };
    let rendered = json_document::json_document_text(heap, receiver)?;
    if rendered.as_bytes().first() != Some(&b'{') {
        return Err(MemoryError::JsonKindMismatch);
    }
    let name_handle = Handle(u32::try_from(*name_word).map_err(|_| MemoryError::Internal)?);
    let value_handle = Handle(u32::try_from(*value_word).map_err(|_| MemoryError::Internal)?);
    let key = text_content(heap, name_handle)?;
    let value_text = json_document::json_document_text(heap, value_handle)?;
    let mut parsed: serde_json::Value =
        serde_json::from_str(&rendered).map_err(|_| MemoryError::Internal)?;
    let parsed_value: serde_json::Value =
        serde_json::from_str(&value_text).map_err(|_| MemoryError::Internal)?;
    let map = parsed
        .as_object_mut()
        .ok_or(MemoryError::JsonKindMismatch)?;
    map.insert(key.to_owned(), parsed_value);
    let updated = serde_json::to_string(&parsed).map_err(|_| MemoryError::Internal)?;
    Ok(HostValue::JsonValue(updated))
}

fn reference_with_element(
    heap: &Heap,
    receiver: Handle,
    arguments: &[u64],
) -> Result<HostValue, MemoryError> {
    let [element_word] = arguments else {
        return Err(MemoryError::Internal);
    };
    let rendered = json_document::json_document_text(heap, receiver)?;
    if rendered.as_bytes().first() != Some(&b'[') {
        return Err(MemoryError::JsonKindMismatch);
    }
    let element_handle = Handle(u32::try_from(*element_word).map_err(|_| MemoryError::Internal)?);
    let element_text = json_document::json_document_text(heap, element_handle)?;
    let inner = rendered
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .ok_or(MemoryError::Internal)?;
    let updated = if inner.is_empty() {
        format!("[{element_text}]")
    } else {
        format!("[{inner},{element_text}]")
    };
    Ok(HostValue::JsonValue(updated))
}

fn direct_build_route(
    heap: &mut Heap,
    receiver: Handle,
    operation: &EffectOperation,
    words: (&[u64], &[Handle], u32),
) -> Result<Vec<u64>, MemoryError> {
    let (argument_words, roots, _) = words;
    let call = LocalJsonBuildCall::new(receiver, operation, argument_words, roots);
    let word = local_json_build(heap, call)?.ok_or(MemoryError::Internal)?;
    Ok(vec![word])
}

fn verify_heap_equivalence<Route>(
    base_heap: &Heap,
    receiver: Handle,
    operation: &EffectOperation,
    call: (&[u64], &[Handle], u32),
    candidate: Route,
) -> Result<(), MemoryError>
where
    Route: Fn(
        &mut Heap,
        Handle,
        &EffectOperation,
        (&[u64], &[Handle], u32),
    ) -> Result<Vec<u64>, MemoryError>,
{
    let mut old_heap = base_heap.clone();
    let mut new_heap = base_heap.clone();
    let old_result = reference_route(&mut old_heap, receiver, operation, call);
    let new_result = candidate(&mut new_heap, receiver, operation, call);
    assert_eq!(old_result, new_result, "{}", operation.identity);
    assert_eq!(old_heap, new_heap, "{}", operation.identity);
    Ok(())
}

fn find_minimum_cells<Setup>(
    setup: &Setup,
    operation: &EffectOperation,
) -> Result<Option<u64>, MemoryError>
where
    Setup: Fn(MemoryOptions) -> Result<(Heap, Handle, Vec<u64>, Vec<Handle>), MemoryError>,
{
    let (mut probe, receiver, words, roots) = setup(MemoryOptions::default())?;
    if reference_route(&mut probe, receiver, operation, (&words, &roots, 0)).is_err() {
        return Ok(None);
    }
    let mut low = 0_u64;
    let mut high = 64_u64;
    while high < (1 << 20) {
        let options = MemoryOptions {
            cells: high,
            ..MemoryOptions::default()
        };
        let succeeds = match setup(options) {
            Ok((mut heap, receiver, words, roots)) => {
                reference_route(&mut heap, receiver, operation, (&words, &roots, 0)).is_ok()
            }
            Err(_) => false,
        };
        if succeeds {
            break;
        }
        low = high;
        high = high.saturating_mul(2);
    }
    while low < high {
        let middle = low.saturating_add(high.saturating_sub(low) / 2);
        let options = MemoryOptions {
            cells: middle,
            ..MemoryOptions::default()
        };
        let succeeds = match setup(options) {
            Ok((mut heap, receiver, words, roots)) => {
                reference_route(&mut heap, receiver, operation, (&words, &roots, 0)).is_ok()
            }
            Err(_) => false,
        };
        if succeeds {
            high = middle;
        } else {
            low = middle.saturating_add(1);
        }
    }
    Ok(Some(low))
}

fn verify_with_cell_limits<Setup, Route>(
    setup: Setup,
    operation: &EffectOperation,
    candidate: Route,
) -> Result<(), MemoryError>
where
    Setup: Fn(MemoryOptions) -> Result<(Heap, Handle, Vec<u64>, Vec<Handle>), MemoryError>,
    Route: Fn(
        &mut Heap,
        Handle,
        &EffectOperation,
        (&[u64], &[Handle], u32),
    ) -> Result<Vec<u64>, MemoryError>,
{
    let (heap, receiver, words, roots) = setup(MemoryOptions::default())?;
    verify_heap_equivalence(&heap, receiver, operation, (&words, &roots, 0), &candidate)?;
    let (forced, receiver, words, roots) = setup(MemoryOptions {
        collection: CollectionPolicy::Forced,
        ..MemoryOptions::default()
    })?;
    verify_heap_equivalence(
        &forced,
        receiver,
        operation,
        (&words, &roots, 0),
        &candidate,
    )?;
    if let Some(minimum) = find_minimum_cells(&setup, operation)? {
        for deficit in [0_u64, 1, 2] {
            let options = MemoryOptions {
                cells: minimum.saturating_sub(deficit),
                ..MemoryOptions::default()
            };
            if let Ok((limited, receiver, words, roots)) = setup(options) {
                verify_heap_equivalence(
                    &limited,
                    receiver,
                    operation,
                    (&words, &roots, 0),
                    &candidate,
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn scalar_constructors_match_reference_and_limits() -> Result<(), MemoryError> {
    for identity in ["json_null", "json_array", "json_object"] {
        let operation = known_operation(identity)?;
        verify_with_cell_limits(
            |options| Ok((Heap::new(options), Handle(0), Vec::new(), Vec::new())),
            operation,
            direct_build_route,
        )?;
    }
    let bool_op = known_operation("json_boolean")?;
    for flag in [0_u64, 1] {
        verify_with_cell_limits(
            |options| Ok((Heap::new(options), Handle(0), vec![flag], Vec::new())),
            bool_op,
            direct_build_route,
        )?;
    }
    let int_op = known_operation("json_integer")?;
    for value in [0_i64, -1, 42, i64::MIN, i64::MAX] {
        let word = u64::from_ne_bytes(value.to_ne_bytes());
        verify_with_cell_limits(
            |options| Ok((Heap::new(options), Handle(0), vec![word], Vec::new())),
            int_op,
            direct_build_route,
        )?;
    }
    let real_op = known_operation("json_real")?;
    for value in [0.0_f64, -0.0, 1.0, 1e21, 5e-324, f64::NAN, f64::INFINITY] {
        verify_with_cell_limits(
            |options| {
                Ok((
                    Heap::new(options),
                    Handle(0),
                    vec![value.to_bits()],
                    Vec::new(),
                ))
            },
            real_op,
            direct_build_route,
        )?;
    }
    let str_op = known_operation("json_string")?;
    for sample in ["", "hola", "quote\"slash\\ñ😀"] {
        verify_with_cell_limits(
            |options| {
                let mut heap = Heap::new(options);
                let text = new_text(&mut heap, sample, false, &[])?;
                Ok((heap, Handle(0), vec![u64::from(text.0)], vec![text]))
            },
            str_op,
            direct_build_route,
        )?;
    }
    Ok(())
}

#[test]
fn with_field_and_element_match_reference_across_edge_cases() -> Result<(), MemoryError> {
    let with_field = known_operation("json_with_field")?;
    let with_element = known_operation("json_with_element")?;
    for key_name in ["alpha", "beta", "gamma", "added", ""] {
        verify_with_cell_limits(
            |options| {
                let mut heap = Heap::new(options);
                let (outer, inner) = json_documents::interior_view(&mut heap)?;
                let name = new_text(&mut heap, key_name, false, &[outer, inner])?;
                let value = json_document::new_json_document(
                    &mut heap,
                    r#"{"nested":[1,"two",true,null]}"#,
                    &[outer, inner, name],
                )?;
                Ok((
                    heap,
                    inner,
                    vec![u64::from(name.0), u64::from(value.0)],
                    vec![outer, inner, name, value],
                ))
            },
            with_field,
            direct_build_route,
        )?;
    }
    verify_with_cell_limits(
        |options| {
            let mut heap = Heap::new(options);
            let object = json_document::new_json_document(&mut heap, r#"{"a":1}"#, &[])?;
            let name = new_text(&mut heap, "self", false, &[object])?;
            Ok((
                heap,
                object,
                vec![u64::from(name.0), u64::from(object.0)],
                vec![object, name],
            ))
        },
        with_field,
        direct_build_route,
    )?;
    for depth in [64_usize, 65, 4096] {
        let deep = json_documents::nested_array(depth);
        let mut heap = Heap::new(MemoryOptions::default());
        let array = json_document::new_json_document(&mut heap, &deep, &[])?;
        let extra = json_document::new_json_document(&mut heap, "7", &[array])?;
        verify_heap_equivalence(
            &heap,
            array,
            with_element,
            (&[u64::from(extra.0)], &[array, extra], 0),
            direct_build_route,
        )?;
    }
    let mut mismatch_heap = Heap::new(MemoryOptions::default());
    let array = json_document::new_json_document(&mut mismatch_heap, "[1,2]", &[])?;
    let name = new_text(&mut mismatch_heap, "k", false, &[array])?;
    verify_heap_equivalence(
        &mismatch_heap,
        array,
        with_field,
        (&[u64::from(name.0), u64::from(array.0)], &[array, name], 0),
        direct_build_route,
    )?;
    Ok(())
}

fn direct_query_route(
    heap: &mut Heap,
    receiver: Handle,
    operation: &EffectOperation,
    words: (&[u64], &[Handle], u32),
) -> Result<Vec<u64>, MemoryError> {
    let (_, roots, result_class) = words;
    let value = local_json_query(heap, receiver, operation)?.ok_or(MemoryError::Internal)?;
    host_reply_words(
        heap,
        &HostReply::Committed(value),
        (operation, result_class),
        roots,
    )
}

#[test]
fn direct_json_queries_match_old_route_including_numeric_edges_and_keys_limits()
-> Result<(), MemoryError> {
    let queries = [
        "json_kind",
        "json_as_boolean",
        "json_as_integer",
        "json_as_real",
        "json_as_text",
        "json_length",
        "json_keys",
    ];
    let samples = [
        "null",
        "true",
        "false",
        "-0",
        "1e400",
        "9223372036854775808",
        "1.5",
        "\"123\"",
        "\"texto\"",
        "[1,2,3]",
        r#"{"z":1,"a":2,"m":3}"#,
    ];
    for identity in queries {
        let operation = known_operation(identity)?;
        for sample in samples {
            let mut heap = Heap::new(MemoryOptions::default());
            let document = json_document::new_json_document(&mut heap, sample, &[])?;
            verify_heap_equivalence(
                &heap,
                document,
                operation,
                (&[], &[document], 0),
                direct_query_route,
            )?;
        }
    }
    let keys_operation = known_operation("json_keys")?;
    verify_with_cell_limits(
        |options| {
            let mut heap = Heap::new(options);
            let document =
                json_document::new_json_document(&mut heap, r#"{"alpha":1,"beta":2}"#, &[])?;
            Ok((heap, document, Vec::new(), vec![document]))
        },
        keys_operation,
        direct_query_route,
    )?;
    Ok(())
}

#[test]
fn render_text_matches_reference_across_corpus_and_limits() -> Result<(), MemoryError> {
    let text_operation = known_operation("json_text")?;
    for source in json_documents::corpus_documents() {
        let mut heap = Heap::new(MemoryOptions::default());
        let document = json_document::new_json_document(&mut heap, &source, &[])?;
        let words = [u64::from(document.0)];
        let roots = [document];
        verify_heap_equivalence(
            &heap,
            Handle(0),
            text_operation,
            (&words, &roots, 0),
            direct_build_route,
        )?;
    }
    verify_with_cell_limits(
        |options| {
            let mut heap = Heap::new(options);
            let (outer, inner) = json_documents::interior_view(&mut heap)?;
            Ok((
                heap,
                Handle(0),
                vec![u64::from(inner.0)],
                vec![outer, inner],
            ))
        },
        text_operation,
        direct_build_route,
    )?;
    Ok(())
}
