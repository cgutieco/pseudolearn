use super::memory::memory_fault;
use super::{Flow, Machine};
use crate::Fault;
use crate::load::memory::CollectionOperation;
use pseudolearn_library::CollectionRequest;

impl Machine<'_> {
    pub(super) fn collection_operation(
        &mut self,
        operation: &CollectionOperation,
    ) -> Result<Flow, Fault> {
        let arguments = operation
            .sources
            .iter()
            .map(|source| self.read_value(source.source))
            .collect::<Result<Vec<_>, _>>()?;
        let cells = allocation_cells(operation.layout);
        let allocating = matches!(
            operation.command,
            pseudolearn_runtime::CollectionCommand::Clone
                | pseudolearn_runtime::CollectionCommand::New
                | pseudolearn_runtime::CollectionCommand::Store
                | pseudolearn_runtime::CollectionCommand::Insert
                | pseudolearn_runtime::CollectionCommand::Remove
        );
        let roots = if operation.command == pseudolearn_runtime::CollectionCommand::Clone {
            self.memory_roots()?
        } else if allocating {
            self.collection_roots(cells)?
        } else {
            Vec::new()
        };
        let request = CollectionRequest {
            command: operation.command,
            layout: operation.layout,
            key: operation.key,
            leaf: operation.leaf,
            arguments: &arguments,
        };
        let result = pseudolearn_library::collection_operation(&mut self.heap, &request, &roots)
            .map_err(memory_fault)?;
        if let Some(destination) = operation.destination {
            self.write_result(destination, result)?;
        }
        Ok(Flow::Continue)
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
        let roots = self.memory_roots()?;
        pseudolearn_runtime::vector_sort_natural(&mut self.heap, handle, kind, &roots)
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
