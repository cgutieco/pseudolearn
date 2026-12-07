use super::JsonNode;
use super::heap::read_node;
use super::text_words::read_text_into;
use crate::{Handle, Heap, MemoryError};
use pseudolearn_abi::json_layout::JsonNodeKind;

struct CopyFrame {
    block: Handle,
    next_child: Option<usize>,
    parent_index: usize,
    previous_child: Option<usize>,
}

#[derive(Default)]
pub(super) struct JsonSubtreeBuilder {
    nodes: Vec<JsonNode>,
    text: Vec<u8>,
}

impl JsonSubtreeBuilder {
    pub(super) fn nodes(&self) -> &[JsonNode] {
        &self.nodes
    }

    pub(super) fn text(&self) -> &[u8] {
        &self.text
    }

    pub(super) fn push_root(&mut self, kind: JsonNodeKind) -> Result<usize, MemoryError> {
        let index = self.nodes.len();
        self.nodes
            .try_reserve(1)
            .map_err(|_| MemoryError::Resource)?;
        self.nodes.push(JsonNode {
            kind,
            first_child: None,
            child_count: 0,
            next_sibling: None,
            name_offset: 0,
            name_length: 0,
            value_offset: 0,
            value_length: 0,
        });
        Ok(index)
    }

    pub(super) fn copy_subtree_named(
        &mut self,
        heap: &Heap,
        source: (Handle, usize, &[u8]),
        parent: (usize, &mut Option<usize>),
    ) -> Result<(), MemoryError> {
        let (block, node_index, name) = source;
        let (parent_index, previous_child) = parent;
        let node = read_node(heap, block, node_index)?;
        let emitted = self.emit_node_with_name(heap, (block, &node), name)?;
        self.link_child(parent_index, previous_child, emitted)?;
        if let Some(first_child) = node.first_child {
            self.copy_descendants(heap, block, (emitted, first_child))?;
        }
        Ok(())
    }

    pub(super) fn copy_subtree_with_own_name(
        &mut self,
        heap: &Heap,
        source: (Handle, usize),
        parent: (usize, &mut Option<usize>),
    ) -> Result<(), MemoryError> {
        let (block, node_index) = source;
        let (parent_index, previous_child) = parent;
        let node = read_node(heap, block, node_index)?;
        let emitted = self.emit_node_own_name(heap, block, &node)?;
        self.link_child(parent_index, previous_child, emitted)?;
        if let Some(first_child) = node.first_child {
            self.copy_descendants(heap, block, (emitted, first_child))?;
        }
        Ok(())
    }

    fn copy_descendants(
        &mut self,
        heap: &Heap,
        block: Handle,
        root: (usize, usize),
    ) -> Result<(), MemoryError> {
        let (parent_index, first_child) = root;
        let mut stack = Vec::new();
        stack.try_reserve(1).map_err(|_| MemoryError::Resource)?;
        stack.push(CopyFrame {
            block,
            next_child: Some(first_child),
            parent_index,
            previous_child: None,
        });
        while let Some(frame) = stack.last_mut() {
            let Some(child_index) = frame.next_child else {
                stack.pop();
                continue;
            };
            let child_node = read_node(heap, frame.block, child_index)?;
            frame.next_child = child_node.next_sibling;
            let emitted = self.emit_node_own_name(heap, frame.block, &child_node)?;
            let parent = frame.parent_index;
            self.link_child(parent, &mut frame.previous_child, emitted)?;
            if let Some(grandchild) = child_node.first_child {
                let source_block = frame.block;
                stack.try_reserve(1).map_err(|_| MemoryError::Resource)?;
                stack.push(CopyFrame {
                    block: source_block,
                    next_child: Some(grandchild),
                    parent_index: emitted,
                    previous_child: None,
                });
            }
        }
        Ok(())
    }

    fn emit_node_with_name(
        &mut self,
        heap: &Heap,
        source: (Handle, &JsonNode),
        name: &[u8],
    ) -> Result<usize, MemoryError> {
        let name_offset = self.text.len();
        self.text
            .try_reserve(name.len())
            .map_err(|_| MemoryError::Resource)?;
        self.text.extend_from_slice(name);
        self.finish_emit(heap, source, (name_offset, name.len()))
    }

    fn emit_node_own_name(
        &mut self,
        heap: &Heap,
        block: Handle,
        node: &JsonNode,
    ) -> Result<usize, MemoryError> {
        let name_offset = self.text.len();
        read_text_into(
            heap,
            block,
            (node.name_offset, node.name_length),
            &mut self.text,
        )?;
        self.finish_emit(heap, (block, node), (name_offset, node.name_length))
    }

    fn finish_emit(
        &mut self,
        heap: &Heap,
        source: (Handle, &JsonNode),
        name_span: (usize, usize),
    ) -> Result<usize, MemoryError> {
        let (block, node) = source;
        let (name_offset, name_length) = name_span;
        let (value_offset, value_length) = if has_scalar_text(node.kind) {
            let offset = self.text.len();
            read_text_into(
                heap,
                block,
                (node.value_offset, node.value_length),
                &mut self.text,
            )?;
            (offset, node.value_length)
        } else {
            (0, 0)
        };
        let index = self.nodes.len();
        self.nodes
            .try_reserve(1)
            .map_err(|_| MemoryError::Resource)?;
        self.nodes.push(JsonNode {
            kind: node.kind,
            first_child: None,
            child_count: 0,
            next_sibling: None,
            name_offset,
            name_length,
            value_offset,
            value_length,
        });
        Ok(index)
    }

    fn link_child(
        &mut self,
        parent_index: usize,
        previous_child: &mut Option<usize>,
        child_index: usize,
    ) -> Result<(), MemoryError> {
        let target = match *previous_child {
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
                    .get_mut(parent_index)
                    .ok_or(MemoryError::Internal)?
                    .first_child
            }
        };
        *target = Some(child_index);
        *previous_child = Some(child_index);
        let parent_node = self
            .nodes
            .get_mut(parent_index)
            .ok_or(MemoryError::Internal)?;
        parent_node.child_count = parent_node.child_count.saturating_add(1);
        Ok(())
    }
}

fn has_scalar_text(kind: JsonNodeKind) -> bool {
    matches!(
        kind,
        JsonNodeKind::Boolean | JsonNodeKind::Number | JsonNodeKind::String
    )
}
