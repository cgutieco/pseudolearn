use super::{
    json_as_boolean, json_as_text, json_field_view, json_keys, json_kind, json_length,
    json_number_token, new_json_document,
};
use crate::{Heap, MemoryError, MemoryOptions};
use pseudolearn_abi::json_layout::JsonNodeKind;

#[test]
fn query_functions_read_scalars_containers_and_interior_views() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let doc = new_json_document(
        &mut heap,
        r#"{"b":true,"n":-0,"s":"hola","a":[1,2,3],"o":{"z":1,"a":2}}"#,
        &[],
    )?;
    assert_eq!(json_kind(&heap, doc)?, JsonNodeKind::Object);
    assert_eq!(json_length(&heap, doc)?, 5);
    assert_eq!(json_keys(&heap, doc)?, vec!["b", "n", "s", "a", "o"]);

    let boolean = json_field_view(&mut heap, doc, "b", &[doc])?.ok_or(MemoryError::Internal)?;
    assert_eq!(json_as_boolean(&heap, boolean)?, Some(true));
    assert_eq!(json_as_text(&heap, boolean)?, None);
    assert_eq!(json_length(&heap, boolean)?, 0);

    let number =
        json_field_view(&mut heap, doc, "n", &[doc, boolean])?.ok_or(MemoryError::Internal)?;
    assert_eq!(json_number_token(&heap, number)?, Some("-0".to_owned()));
    assert_eq!(json_as_boolean(&heap, number)?, None);

    let string = json_field_view(&mut heap, doc, "s", &[doc])?.ok_or(MemoryError::Internal)?;
    assert_eq!(json_as_text(&heap, string)?, Some("hola".to_owned()));

    let array = json_field_view(&mut heap, doc, "a", &[doc])?.ok_or(MemoryError::Internal)?;
    assert_eq!(json_length(&heap, array)?, 3);
    assert_eq!(json_keys(&heap, array)?, Vec::<String>::new());

    let nested = json_field_view(&mut heap, doc, "o", &[doc])?.ok_or(MemoryError::Internal)?;
    assert_eq!(json_keys(&heap, nested)?, vec!["z", "a"]);
    Ok(())
}
