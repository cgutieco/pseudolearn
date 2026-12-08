use super::memory::memory_fault;
use super::{Flow, Machine};
use crate::Fault;
use crate::load::memory::CollectionOperation;
use pseudolearn_library::CollectionRequest;

pub(super) const INLINE_COLLECTION_ARGUMENTS: usize = 8;

pub(super) enum CollectionArguments {
    Inline([u64; INLINE_COLLECTION_ARGUMENTS], usize),
    Heap(Vec<u64>),
}

impl CollectionArguments {
    pub(super) fn as_slice(&self) -> &[u64] {
        match self {
            Self::Inline(values, count) => values.get(..*count).unwrap_or(values),
            Self::Heap(values) => values.as_slice(),
        }
    }
}

impl Machine<'_> {
    pub(super) fn read_collection_arguments(
        &self,
        operation: &CollectionOperation,
    ) -> Result<CollectionArguments, Fault> {
        let count = operation.sources.len();
        if count <= INLINE_COLLECTION_ARGUMENTS {
            let mut values = [0u64; INLINE_COLLECTION_ARGUMENTS];
            for (slot, source) in values.iter_mut().zip(&operation.sources) {
                *slot = self.read_value(source.source)?;
            }
            return Ok(CollectionArguments::Inline(values, count));
        }
        let values = operation
            .sources
            .iter()
            .map(|source| self.read_value(source.source))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(CollectionArguments::Heap(values))
    }

    pub(super) fn collection_operation(
        &mut self,
        operation: &CollectionOperation,
    ) -> Result<Flow, Fault> {
        let argument_storage = self.read_collection_arguments(operation)?;
        let arguments = argument_storage.as_slice();
        let roots = self.collection_operation_roots(operation, arguments)?;
        let request = CollectionRequest {
            command: operation.command,
            layout: operation.layout,
            key: operation.key,
            leaf: operation.leaf,
            arguments,
        };
        let result = pseudolearn_library::collection_operation(&mut self.heap, &request, &roots)
            .map_err(memory_fault)?;
        if let Some(destination) = operation.destination {
            self.write_result(destination, result)?;
        }
        Ok(Flow::Continue)
    }

    fn collection_operation_roots(
        &mut self,
        operation: &CollectionOperation,
        arguments: &[u64],
    ) -> Result<Vec<pseudolearn_runtime::Handle>, Fault> {
        if operation.command == pseudolearn_runtime::CollectionCommand::Clone {
            let source = arguments
                .first()
                .copied()
                .ok_or(crate::evaluate::INVALID_BYTECODE)?;
            let handle = pseudolearn_runtime::Handle(
                u32::try_from(source).map_err(|_| crate::evaluate::INVALID_BYTECODE)?,
            );
            let length =
                pseudolearn_runtime::collection_length(&self.heap, handle).map_err(memory_fault)?;
            let clone_cells = operation
                .layout
                .logical_cells(length)
                .unwrap_or(u64::MAX)
                .saturating_add(1);
            return self.collection_roots(clone_cells);
        }
        let allocating = matches!(
            operation.command,
            pseudolearn_runtime::CollectionCommand::New
                | pseudolearn_runtime::CollectionCommand::Store
                | pseudolearn_runtime::CollectionCommand::Insert
                | pseudolearn_runtime::CollectionCommand::Remove
        );
        if allocating {
            self.collection_roots(allocation_cells(operation.layout))
        } else {
            Ok(Vec::new())
        }
    }

    pub(super) fn call_natural_sort(
        &mut self,
        site: &crate::load::CallSite,
        kind_code: u32,
    ) -> Result<Flow, Fault> {
        let entry = self
            .current
            .moves
            .get(site.arguments_start..site.arguments_end)
            .and_then(|moves| moves.first())
            .copied()
            .ok_or(crate::evaluate::INVALID_BYTECODE)?;
        let slot = self
            .cursor
            .reference_base
            .wrapping_add(usize::from(entry.source));
        let handle = pseudolearn_runtime::Handle(
            *self
                .references
                .get(slot)
                .ok_or(crate::evaluate::INVALID_BYTECODE)?,
        );
        let kind = pseudolearn_runtime::NaturalSortKind::from_code(kind_code)
            .ok_or(crate::evaluate::INVALID_BYTECODE)?;
        self.prepare_inspect_memory()?;
        let mut roots = lazy_roots!(self);
        pseudolearn_runtime::vector_sort_natural_with_roots(
            &mut self.heap,
            handle,
            kind,
            &mut roots,
        )
        .map_err(memory_fault)?;
        self.cursor.program_counter = self.natural_sort_continuation(site.return_point)?;
        Ok(Flow::Continue)
    }

    fn natural_sort_continuation(&self, return_point: usize) -> Result<usize, Fault> {
        let fast = self
            .current
            .continuations
            .get(return_point)
            .copied()
            .ok_or(crate::evaluate::INVALID_BYTECODE)?;
        if self.probed {
            Ok(self
                .current
                .fast_to_probed_returns
                .get(fast)
                .copied()
                .unwrap_or(fast))
        } else {
            Ok(fast)
        }
    }
}

fn allocation_cells(layout: pseudolearn_runtime::VectorLayout) -> u64 {
    u64::from(layout.scalar_words)
        .saturating_add(u64::from(layout.reference_words))
        .saturating_add(2)
}
