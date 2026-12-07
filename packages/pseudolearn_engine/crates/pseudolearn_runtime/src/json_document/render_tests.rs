use super::{json_document_text, json_document_text_into, json_field_view, new_json_document};
use crate::{Heap, MemoryError, MemoryOptions};

#[test]
fn render_handles_empty_containers_control_escapes_numbers_and_interior_views()
-> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    for source in ["{}", "[]", "1.0", r#""\u001f\"\\ñ""#] {
        let document = new_json_document(&mut heap, source, &[])?;
        let mut bytes = Vec::new();
        json_document_text_into(&heap, document, &mut bytes)?;
        assert_eq!(std::str::from_utf8(&bytes).unwrap_or_default(), source);
        assert_eq!(json_document_text(&heap, document)?, source);
    }
    let outer = new_json_document(&mut heap, r#"{"outer":{"inner":[1.0,null,true]}}"#, &[])?;
    let inner =
        json_field_view(&mut heap, outer, "outer", &[outer])?.ok_or(MemoryError::Internal)?;
    assert_eq!(
        json_document_text(&heap, inner)?,
        r#"{"inner":[1.0,null,true]}"#
    );
    Ok(())
}
