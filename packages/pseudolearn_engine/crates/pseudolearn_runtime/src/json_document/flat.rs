use super::JsonNode;
use super::reader::JsonReader;
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::json_layout::JsonNodeKind;

struct Container {
    node: usize,
    object: bool,
    previous: Option<usize>,
}

#[derive(Default)]
struct FlatBuilder {
    nodes: Vec<JsonNode>,
    text: Vec<u8>,
}

pub(super) fn allocate_document(
    heap: &mut Heap,
    source: &str,
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    let builder = flatten(source)?;
    super::flat_store::allocate_block(heap, &builder.nodes, &builder.text, roots)
}

fn flatten(source: &str) -> Result<FlatBuilder, MemoryError> {
    let mut reader = JsonReader::new(source);
    let mut builder = FlatBuilder::default();
    let mut open: Vec<Container> = Vec::new();
    let mut name: Option<String> = None;
    loop {
        let opened = builder.push_value(&mut reader, name.take(), &mut open)?;
        if !settle(&mut reader, &mut open, opened)? {
            return Ok(builder);
        }
        if open.last().is_some_and(|container| container.object) {
            name = Some(reader.key()?);
        }
    }
}

fn settle(
    reader: &mut JsonReader<'_>,
    open: &mut Vec<Container>,
    opened: bool,
) -> Result<bool, MemoryError> {
    let mut expects_element = opened;
    loop {
        match reader.peek() {
            Some(b']' | b'}') => {
                open.pop().ok_or(MemoryError::Internal)?;
                reader.skip();
                expects_element = false;
            }
            Some(b',') if !expects_element && !open.is_empty() => {
                reader.skip();
                return Ok(true);
            }
            Some(_) if expects_element => return Ok(true),
            None if open.is_empty() => return Ok(false),
            _ => return Err(MemoryError::Internal),
        }
    }
}

impl FlatBuilder {
    fn push_value(
        &mut self,
        reader: &mut JsonReader<'_>,
        name: Option<String>,
        open: &mut Vec<Container>,
    ) -> Result<bool, MemoryError> {
        let (kind, scalar) = reader.value()?;
        let index = self.nodes.len();
        let (name_offset, name_length) = self.append_text(name.as_deref().unwrap_or_default())?;
        let (value_offset, value_length) = match scalar {
            Some(value) => self.append_text(&value)?,
            None => (0, 0),
        };
        self.nodes
            .try_reserve(1)
            .map_err(|_| MemoryError::Resource)?;
        self.nodes.push(JsonNode {
            kind,
            first_child: None,
            child_count: 0,
            next_sibling: None,
            name_offset,
            name_length,
            value_offset,
            value_length,
        });
        if let Some(parent) = open.last_mut() {
            self.link(parent, index)?;
        }
        let container = matches!(kind, JsonNodeKind::Array | JsonNodeKind::Object);
        if container {
            open.try_reserve(1).map_err(|_| MemoryError::Resource)?;
            open.push(Container {
                node: index,
                object: kind == JsonNodeKind::Object,
                previous: None,
            });
        }
        Ok(container)
    }

    fn link(&mut self, parent: &mut Container, child: usize) -> Result<(), MemoryError> {
        let older = match parent.previous {
            Some(previous) => {
                &mut self
                    .nodes
                    .get_mut(previous)
                    .ok_or(MemoryError::Internal)?
                    .next_sibling
            }
            None => {
                &mut self
                    .nodes
                    .get_mut(parent.node)
                    .ok_or(MemoryError::Internal)?
                    .first_child
            }
        };
        *older = Some(child);
        parent.previous = Some(child);
        let parent_node = self
            .nodes
            .get_mut(parent.node)
            .ok_or(MemoryError::Internal)?;
        parent_node.child_count = parent_node.child_count.saturating_add(1);
        Ok(())
    }

    fn append_text(&mut self, value: &str) -> Result<(usize, usize), MemoryError> {
        let offset = self.text.len();
        self.text
            .try_reserve(value.len())
            .map_err(|_| MemoryError::Resource)?;
        self.text.extend_from_slice(value.as_bytes());
        Ok((offset, value.len()))
    }
}
