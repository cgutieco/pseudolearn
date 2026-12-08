use super::Machine;

impl Machine<'_> {
    pub(super) fn visible_span(&self, position: usize) -> Option<pseudolearn_bytecode::SourceSpan> {
        if self.current.is_collection_helper {
            let frame = self
                .frames
                .iter()
                .rev()
                .find(|frame| !frame.function.is_collection_helper)?;
            let fast = *frame.function.continuations.get(frame.return_point)?;
            let position = if self.probed {
                frame
                    .function
                    .fast_to_probed_returns
                    .get(fast)
                    .copied()
                    .unwrap_or(fast)
            } else {
                fast
            };
            return frame.function.span(position.saturating_sub(1), self.probed);
        }
        self.current.span(position, self.probed)
    }

    pub(crate) fn current_depth(&self) -> u32 {
        self.visible_depth
    }

    pub(super) fn recompute_visible_depth(&mut self) {
        self.visible_depth = u32::try_from(
            self.frames
                .iter()
                .filter(|frame| !frame.function.is_collection_helper)
                .count()
                .saturating_add(usize::from(!self.current.is_collection_helper)),
        )
        .unwrap_or(1);
    }
}
