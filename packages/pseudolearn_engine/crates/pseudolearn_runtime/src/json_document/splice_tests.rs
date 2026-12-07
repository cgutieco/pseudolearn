use super::{json_document_text, json_with_element, json_with_field, new_json_document};
use crate::{Heap, MemoryError, MemoryOptions};

#[test]
fn with_field_handles_empty_object_single_field_and_empty_name() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let empty = new_json_document(&mut heap, "{}", &[])?;
    let five = new_json_document(&mut heap, "5", &[empty])?;
    let with_empty_key = json_with_field(&mut heap, empty, ("", five), &[empty, five])?;
    assert_eq!(json_document_text(&heap, with_empty_key)?, r#"{"":5}"#);

    let six = new_json_document(&mut heap, "6", &[with_empty_key])?;
    let replaced = json_with_field(&mut heap, with_empty_key, ("", six), &[with_empty_key, six])?;
    assert_eq!(json_document_text(&heap, replaced)?, r#"{"":6}"#);
    Ok(())
}

#[test]
fn with_field_and_element_reject_wrong_kind_without_mutating_heap() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let array = new_json_document(&mut heap, "[1]", &[])?;
    let object = new_json_document(&mut heap, "{}", &[array])?;
    let snapshot = heap.clone();
    assert_eq!(
        json_with_field(&mut heap, array, ("a", object), &[array, object]),
        Err(MemoryError::JsonKindMismatch)
    );
    assert_eq!(heap, snapshot);
    assert_eq!(
        json_with_element(&mut heap, object, array, &[array, object]),
        Err(MemoryError::JsonKindMismatch)
    );
    assert_eq!(heap, snapshot);
    Ok(())
}
