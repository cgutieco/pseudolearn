use super::JsonNode;
use super::heap::{node_count, read_node, view_parts};
use super::text_words::read_text_into;
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::json_layout::{JSON_BLOCK_TEXT_LENGTH_WORD_OFFSET, JsonNodeKind};

#[derive(Clone, Copy)]
struct Document<'heap> {
    heap: &'heap Heap,
    block: Handle,
}

struct ContainerFrame {
    next_child: Option<usize>,
    object: bool,
    emitted_any: bool,
}

pub fn render_cells_bound(heap: &Heap, document: Handle) -> Option<u64> {
    let (block, _) = view_parts(heap, document).ok()?;
    let nodes = node_count(heap, block).ok()?;
    let text_length =
        usize::try_from(heap.word(block, JSON_BLOCK_TEXT_LENGTH_WORD_OFFSET).ok()?).ok()?;
    let escaped_bytes = text_length.checked_mul(6)?;
    let structural_bytes = nodes.checked_mul(8)?.checked_add(8)?;
    let total_bytes = escaped_bytes.checked_add(structural_bytes)?;
    let words = total_bytes.checked_add(7)?.checked_div(8)?;
    u64::try_from(words).ok()?.checked_add(1)
}

pub(super) fn write_node_bytes(
    heap: &Heap,
    block: Handle,
    index: usize,
    output: &mut Vec<u8>,
) -> Result<(), MemoryError> {
    let document = Document { heap, block };
    let mut scratch = Vec::new();
    let mut stack: Vec<ContainerFrame> = Vec::new();
    let root = read_node(heap, block, index)?;
    write_value(document, &root, (&mut scratch, &mut stack), output)?;
    while let Some(frame) = stack.last_mut() {
        let Some(child_index) = frame.next_child else {
            let closing = if frame.object { b'}' } else { b']' };
            stack.pop();
            push_byte(output, closing)?;
            continue;
        };
        if frame.emitted_any {
            push_byte(output, b',')?;
        }
        frame.emitted_any = true;
        let child = read_node(heap, block, child_index)?;
        frame.next_child = child.next_sibling;
        let named = frame.object;
        if named {
            write_quoted_span(
                document,
                (child.name_offset, child.name_length),
                &mut scratch,
                output,
            )?;
            push_byte(output, b':')?;
        }
        write_value(document, &child, (&mut scratch, &mut stack), output)?;
    }
    Ok(())
}

fn write_value(
    document: Document<'_>,
    node: &JsonNode,
    state: (&mut Vec<u8>, &mut Vec<ContainerFrame>),
    output: &mut Vec<u8>,
) -> Result<(), MemoryError> {
    let (scratch, stack) = state;
    match node.kind {
        JsonNodeKind::Null => push_bytes(output, b"null")?,
        JsonNodeKind::Boolean | JsonNodeKind::Number => {
            read_text_into(
                document.heap,
                document.block,
                (node.value_offset, node.value_length),
                output,
            )?;
        }
        JsonNodeKind::String => {
            write_quoted_span(
                document,
                (node.value_offset, node.value_length),
                scratch,
                output,
            )?;
        }
        JsonNodeKind::Array | JsonNodeKind::Object => {
            let object = node.kind == JsonNodeKind::Object;
            push_byte(output, if object { b'{' } else { b'[' })?;
            stack.try_reserve(1).map_err(|_| MemoryError::Resource)?;
            stack.push(ContainerFrame {
                next_child: node.first_child,
                object,
                emitted_any: false,
            });
        }
    }
    Ok(())
}

fn write_quoted_span(
    document: Document<'_>,
    span: (usize, usize),
    scratch: &mut Vec<u8>,
    output: &mut Vec<u8>,
) -> Result<(), MemoryError> {
    scratch.clear();
    read_text_into(document.heap, document.block, span, scratch)?;
    let text = std::str::from_utf8(scratch).map_err(|_| MemoryError::Internal)?;
    serde_json::to_writer(output, text).map_err(|_| MemoryError::Internal)
}

fn push_byte(output: &mut Vec<u8>, byte: u8) -> Result<(), MemoryError> {
    output.try_reserve(1).map_err(|_| MemoryError::Resource)?;
    output.push(byte);
    Ok(())
}

fn push_bytes(output: &mut Vec<u8>, bytes: &[u8]) -> Result<(), MemoryError> {
    output
        .try_reserve(bytes.len())
        .map_err(|_| MemoryError::Resource)?;
    output.extend_from_slice(bytes);
    Ok(())
}
