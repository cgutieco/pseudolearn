use super::flat_store::allocate_block;
use super::heap::{new_view, node_count, read_node, view_parts};
use super::subtree_builder::JsonSubtreeBuilder;
use super::text_words::read_text_bytes;
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::json_layout::{JSON_BLOCK_TEXT_LENGTH_WORD_OFFSET, JsonNodeKind};

pub fn splice_cells_bound(
    heap: &Heap,
    receiver: Handle,
    inserted: Handle,
    extra_name_bytes: usize,
) -> Option<u64> {
    let (receiver_block, _) = view_parts(heap, receiver).ok()?;
    let (inserted_block, _) = view_parts(heap, inserted).ok()?;
    let nodes = node_count(heap, receiver_block)
        .ok()?
        .checked_add(node_count(heap, inserted_block).ok()?)?;
    let receiver_text = usize::try_from(
        heap.word(receiver_block, JSON_BLOCK_TEXT_LENGTH_WORD_OFFSET)
            .ok()?,
    )
    .ok()?;
    let inserted_text = usize::try_from(
        heap.word(inserted_block, JSON_BLOCK_TEXT_LENGTH_WORD_OFFSET)
            .ok()?,
    )
    .ok()?;
    let text_bytes = receiver_text
        .checked_add(inserted_text)?
        .checked_add(extra_name_bytes)?;
    let text_words = text_bytes.checked_add(7)?.checked_div(8)?;
    u64::try_from(nodes)
        .ok()?
        .checked_add(u64::try_from(text_words).ok()?)?
        .checked_add(1)
}

pub fn json_with_field(
    heap: &mut Heap,
    receiver: Handle,
    entry: (&str, Handle),
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let (name, field) = entry;
    let (receiver_block, receiver_index) = view_parts(heap, receiver)?;
    let receiver_node = read_node(heap, receiver_block, receiver_index)?;
    if receiver_node.kind != JsonNodeKind::Object {
        return Err(MemoryError::JsonKindMismatch);
    }
    let field_source = view_parts(heap, field)?;
    let mut builder = JsonSubtreeBuilder::default();
    let root_index = builder.push_root(JsonNodeKind::Object)?;
    copy_object_fields(
        &mut builder,
        heap,
        (receiver_block, &receiver_node, root_index),
        (name.as_bytes(), field_source),
    )?;
    let block = allocate_block(heap, builder.nodes(), builder.text(), roots)?;
    new_view(heap, block, 0, roots)
}

pub fn json_with_element(
    heap: &mut Heap,
    receiver: Handle,
    element: Handle,
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let (receiver_block, receiver_index) = view_parts(heap, receiver)?;
    let receiver_node = read_node(heap, receiver_block, receiver_index)?;
    if receiver_node.kind != JsonNodeKind::Array {
        return Err(MemoryError::JsonKindMismatch);
    }
    let element_source = view_parts(heap, element)?;
    let mut builder = JsonSubtreeBuilder::default();
    let root_index = builder.push_root(JsonNodeKind::Array)?;
    let mut previous = None;
    let mut child = receiver_node.first_child;
    for _ in 0..receiver_node.child_count {
        let child_index = child.ok_or(MemoryError::Internal)?;
        let child_node = read_node(heap, receiver_block, child_index)?;
        builder.copy_subtree_with_own_name(
            heap,
            (receiver_block, child_index),
            (root_index, &mut previous),
        )?;
        child = child_node.next_sibling;
    }
    builder.copy_subtree_named(
        heap,
        (element_source.0, element_source.1, &[]),
        (root_index, &mut previous),
    )?;
    let block = allocate_block(heap, builder.nodes(), builder.text(), roots)?;
    new_view(heap, block, 0, roots)
}

fn copy_object_fields(
    builder: &mut JsonSubtreeBuilder,
    heap: &Heap,
    receiver: (Handle, &super::JsonNode, usize),
    replacement: (&[u8], (Handle, usize)),
) -> Result<(), MemoryError> {
    let (receiver_block, receiver_node, root_index) = receiver;
    let (name_bytes, (field_block, field_index)) = replacement;
    let mut previous = None;
    let mut replaced = false;
    let mut child = receiver_node.first_child;
    for _ in 0..receiver_node.child_count {
        let child_index = child.ok_or(MemoryError::Internal)?;
        let child_node = read_node(heap, receiver_block, child_index)?;
        if name_matches(heap, receiver_block, &child_node, name_bytes)? {
            builder.copy_subtree_named(
                heap,
                (field_block, field_index, name_bytes),
                (root_index, &mut previous),
            )?;
            replaced = true;
        } else {
            builder.copy_subtree_with_own_name(
                heap,
                (receiver_block, child_index),
                (root_index, &mut previous),
            )?;
        }
        child = child_node.next_sibling;
    }
    if !replaced {
        builder.copy_subtree_named(
            heap,
            (field_block, field_index, name_bytes),
            (root_index, &mut previous),
        )?;
    }
    Ok(())
}

fn name_matches(
    heap: &Heap,
    block: Handle,
    node: &super::JsonNode,
    expected: &[u8],
) -> Result<bool, MemoryError> {
    if node.name_length != expected.len() {
        return Ok(false);
    }
    if expected.is_empty() {
        return Ok(true);
    }
    let actual = read_text_bytes(heap, block, node.name_offset, node.name_length)?;
    Ok(actual.as_slice() == expected)
}
