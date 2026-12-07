use super::flat_store::allocate_block;
use super::heap::{new_view, view_parts};
use super::subtree_builder::JsonSubtreeBuilder;
use super::{json_document_text, json_field_view, new_json_document};
use crate::{Heap, MemoryError, MemoryOptions};
use pseudolearn_abi::json_layout::JsonNodeKind;

#[test]
fn subtree_builder_copies_deep_nested_structure_iteratively() -> Result<(), MemoryError> {
    let depth = 512_usize;
    let source = format!("{}1{}", "[".repeat(depth), "]".repeat(depth));
    let mut heap = Heap::new(MemoryOptions::default());
    let document = new_json_document(&mut heap, &source, &[])?;
    let (block, node) = view_parts(&heap, document)?;
    let mut builder = JsonSubtreeBuilder::default();
    let root = builder.push_root(JsonNodeKind::Array)?;
    let mut previous = None;
    builder.copy_subtree_named(&heap, (block, node, &[]), (root, &mut previous))?;
    let copied_block = allocate_block(&mut heap, builder.nodes(), builder.text(), &[document])?;
    let copied = new_view(&mut heap, copied_block, 0, &[document])?;
    assert_eq!(json_document_text(&heap, copied)?, format!("[{source}]"));
    Ok(())
}

#[test]
fn subtree_builder_replaces_interior_view_name_when_named() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let outer = new_json_document(&mut heap, r#"{"old":{"nested":true}}"#, &[])?;
    let inner = json_field_view(&mut heap, outer, "old", &[outer])?.ok_or(MemoryError::Internal)?;
    let (block, node) = view_parts(&heap, inner)?;
    let mut builder = JsonSubtreeBuilder::default();
    let root = builder.push_root(JsonNodeKind::Object)?;
    let mut previous = None;
    builder.copy_subtree_named(&heap, (block, node, b"fresh"), (root, &mut previous))?;
    let copied_block = allocate_block(&mut heap, builder.nodes(), builder.text(), &[outer, inner])?;
    let copied = new_view(&mut heap, copied_block, 0, &[outer, inner])?;
    assert_eq!(
        json_document_text(&heap, copied)?,
        r#"{"fresh":{"nested":true}}"#
    );
    Ok(())
}
