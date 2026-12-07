use crate::json_heap_operations::{LocalJsonBuildCall, is_local_json_build, local_json_build};
use pseudolearn_runtime::{Handle, Heap, MemoryError, MemoryOptions, effect_operation, new_text};

#[test]
fn non_json_operation_returns_none() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let operation = effect_operation("contains").ok_or(MemoryError::Internal)?;
    assert!(!is_local_json_build(operation));
    let call = LocalJsonBuildCall::new(Handle(0), operation, &[], &[]);
    assert_eq!(local_json_build(&mut heap, call)?, None);
    Ok(())
}

#[test]
fn wrong_arity_returns_internal_error() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let integer_operation = effect_operation("json_integer").ok_or(MemoryError::Internal)?;
    let empty_call = LocalJsonBuildCall::new(Handle(0), integer_operation, &[], &[]);
    assert_eq!(
        local_json_build(&mut heap, empty_call),
        Err(MemoryError::Internal)
    );
    let object_operation = effect_operation("json_object").ok_or(MemoryError::Internal)?;
    let extra_call = LocalJsonBuildCall::new(Handle(0), object_operation, &[1], &[]);
    assert_eq!(
        local_json_build(&mut heap, extra_call),
        Err(MemoryError::Internal)
    );
    Ok(())
}

#[test]
fn long_string_above_stack_limit_builds_valid_json_string() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let long_text = "x".repeat(400);
    let text_handle = new_text(&mut heap, &long_text, false, &[])?;
    let operation = effect_operation("json_string").ok_or(MemoryError::Internal)?;
    let words = [u64::from(text_handle.0)];
    let roots = [text_handle];
    let call = LocalJsonBuildCall::new(Handle(0), operation, &words, &roots);
    let built = local_json_build(&mut heap, call)?.ok_or(MemoryError::Internal)?;
    let document = Handle(u32::try_from(built).map_err(|_| MemoryError::Internal)?);
    let rendered = pseudolearn_runtime::json_document::json_document_text(&heap, document)?;
    assert_eq!(rendered, format!("\"{long_text}\""));
    Ok(())
}
