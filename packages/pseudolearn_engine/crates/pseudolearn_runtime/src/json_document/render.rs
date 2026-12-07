use super::JsonNode;
use super::heap::{read_node, read_text};
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::json_layout::JsonNodeKind;

#[derive(Clone, Copy)]
struct Document<'heap> {
    heap: &'heap Heap,
    block: Handle,
}

enum Step {
    Close(char),
    Node {
        index: usize,
        named: bool,
        separated: bool,
    },
}

pub(super) fn write_node(
    heap: &Heap,
    block: Handle,
    index: usize,
    output: &mut String,
) -> Result<(), MemoryError> {
    let document = Document { heap, block };
    let mut pending = vec![Step::Node {
        index,
        named: false,
        separated: false,
    }];
    while let Some(step) = pending.pop() {
        match step {
            Step::Close(closing) => output.push(closing),
            Step::Node {
                index,
                named,
                separated,
            } => {
                if separated {
                    output.push(',');
                }
                let node = read_node(heap, block, index)?;
                if named {
                    write_name(document, &node, output)?;
                }
                write_value(document, &node, output, &mut pending)?;
            }
        }
    }
    Ok(())
}

fn write_value(
    document: Document<'_>,
    node: &JsonNode,
    output: &mut String,
    pending: &mut Vec<Step>,
) -> Result<(), MemoryError> {
    match node.kind {
        JsonNodeKind::Null => output.push_str("null"),
        JsonNodeKind::Boolean | JsonNodeKind::Number => {
            output.push_str(&text_of(document, node.value_offset, node.value_length)?);
        }
        JsonNodeKind::String => {
            output.push_str(&quoted(&text_of(
                document,
                node.value_offset,
                node.value_length,
            )?)?);
        }
        JsonNodeKind::Array | JsonNodeKind::Object => {
            schedule_children(document, node, output, pending)?;
        }
    }
    Ok(())
}

fn schedule_children(
    document: Document<'_>,
    node: &JsonNode,
    output: &mut String,
    pending: &mut Vec<Step>,
) -> Result<(), MemoryError> {
    let object = node.kind == JsonNodeKind::Object;
    output.push(if object { '{' } else { '[' });
    let children = child_indices(document, node)?;
    pending
        .try_reserve(children.len().saturating_add(1))
        .map_err(|_| MemoryError::Resource)?;
    pending.push(Step::Close(if object { '}' } else { ']' }));
    for (position, index) in children.into_iter().enumerate().rev() {
        pending.push(Step::Node {
            index,
            named: object,
            separated: position > 0,
        });
    }
    Ok(())
}

fn child_indices(document: Document<'_>, node: &JsonNode) -> Result<Vec<usize>, MemoryError> {
    let mut children = Vec::new();
    let mut child = node.first_child;
    for _ in 0..node.child_count {
        let index = child.ok_or(MemoryError::Internal)?;
        children.try_reserve(1).map_err(|_| MemoryError::Resource)?;
        children.push(index);
        child = read_node(document.heap, document.block, index)?.next_sibling;
    }
    Ok(children)
}

fn write_name(
    document: Document<'_>,
    node: &JsonNode,
    output: &mut String,
) -> Result<(), MemoryError> {
    output.push_str(&quoted(&text_of(
        document,
        node.name_offset,
        node.name_length,
    )?)?);
    output.push(':');
    Ok(())
}

fn text_of(document: Document<'_>, offset: usize, length: usize) -> Result<String, MemoryError> {
    read_text(document.heap, document.block, offset, length)
}

fn quoted(value: &str) -> Result<String, MemoryError> {
    serde_json::to_string(value).map_err(|_| MemoryError::Internal)
}
