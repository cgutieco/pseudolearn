use pseudolearn_runtime::{Handle, Heap, MemoryError, json_document};

pub fn scalar_documents() -> Vec<String> {
    let mut controls = String::new();
    for code in 0_u32..32 {
        if let Some(character) = char::from_u32(code) {
            controls.push(character);
        }
    }
    let escaped_controls = serde_json::to_string(&controls).unwrap_or_default();
    let escaped_special = serde_json::to_string("quote\"slash\\ñ😀").unwrap_or_default();
    vec![
        "null".to_owned(),
        "true".to_owned(),
        "false".to_owned(),
        "0".to_owned(),
        "-0".to_owned(),
        "42".to_owned(),
        i64::MIN.to_string(),
        i64::MAX.to_string(),
        "0.0".to_owned(),
        "-0.0".to_owned(),
        "1.0".to_owned(),
        "1e21".to_owned(),
        "5e-324".to_owned(),
        "\"\"".to_owned(),
        escaped_controls,
        escaped_special,
        "[]".to_owned(),
        "{}".to_owned(),
    ]
}

pub fn nested_array(depth: usize) -> String {
    let mut output = String::with_capacity(depth.saturating_mul(2).saturating_add(1));
    for _ in 0..depth {
        output.push('[');
    }
    output.push('1');
    for _ in 0..depth {
        output.push(']');
    }
    output
}

pub fn object_with_fields(count: usize) -> String {
    let mut output = String::from("{");
    for ordinal in 0..count {
        if ordinal > 0 {
            output.push(',');
        }
        output.push_str(&format!("\"field_{ordinal}\":{ordinal}"));
    }
    output.push('}');
    output
}

pub fn corpus_documents() -> Vec<String> {
    let mut documents = scalar_documents();
    documents.push(object_with_fields(1));
    documents.push(object_with_fields(50));
    documents.push(r#"{"first":1,"middle":{"inner":[true,"ok",null]},"last":3}"#.to_owned());
    for depth in [63_usize, 64, 65, 129, 4096] {
        documents.push(nested_array(depth));
    }
    documents
}

pub fn interior_view(heap: &mut Heap) -> Result<(Handle, Handle), MemoryError> {
    let outer = json_document::new_json_document(
        heap,
        r#"{"first":{"alpha":1,"beta":2,"gamma":3},"list":[10,20]}"#,
        &[],
    )?;
    let inner = json_document::json_field_view(heap, outer, "first", &[outer])?
        .ok_or(MemoryError::Internal)?;
    Ok((outer, inner))
}
