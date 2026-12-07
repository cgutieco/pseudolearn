use super::Heap;
use crate::CollectionPolicy;

impl Heap {
    pub fn may_collect_within(&self, cells: u64) -> bool {
        let committed = self
            .live_cells
            .saturating_add(self.allocated_cells)
            .saturating_add(cells);
        self.options.collection == CollectionPolicy::Forced
            || committed > self.options.cells
            || self.allocated_cells.saturating_add(cells) >= self.collection_threshold()
    }
}
