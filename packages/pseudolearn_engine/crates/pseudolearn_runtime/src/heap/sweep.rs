use super::Heap;
use super::markset::MarkSet;
use crate::MemoryError;
use pseudolearn_abi::{Handle, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct SweepOutcome {
    pub released: BTreeMap<usize, Vec<usize>>,
    pub live_texts: Vec<Handle>,
    pub text_indexes: Vec<Handle>,
}

impl Heap {
    pub(super) fn sweep(
        &mut self,
        reachable: Option<&MarkSet>,
    ) -> Result<SweepOutcome, MemoryError> {
        let mut outcome = SweepOutcome::default();
        for index in 0..self.blocks.len() {
            let block = *self.blocks.get(index).ok_or(MemoryError::Internal)?;
            if block.is_released() {
                continue;
            }
            let survives = reachable.is_none_or(|marked| marked.contains(block.handle));
            if !survives && !self.is_literal(block.handle)? {
                let (physical, address) = self.release_record(index)?;
                note_released(&mut outcome.released, physical, address)?;
            } else if self.is_text(block.handle)? {
                self.keep_text(block.handle, &mut outcome)?;
            }
        }
        Ok(outcome)
    }

    pub(crate) fn retain_texts(&mut self) -> Result<Vec<Handle>, MemoryError> {
        let outcome = self.sweep(None)?;
        self.finish_sweep(outcome)
    }

    pub(super) fn finish_sweep(
        &mut self,
        mut outcome: SweepOutcome,
    ) -> Result<Vec<Handle>, MemoryError> {
        self.release_text_indexes(&mut outcome)?;
        self.free.merge_released(outcome.released)?;
        super::tuning::retreat_bump(self);
        self.arena.breadcrumbs.clear();
        Ok(outcome.live_texts)
    }

    fn keep_text(&mut self, handle: Handle, outcome: &mut SweepOutcome) -> Result<(), MemoryError> {
        outcome
            .live_texts
            .try_reserve(1)
            .map_err(|_| MemoryError::Resource)?;
        outcome.live_texts.push(handle);
        let index = self.word(handle, STRING_BREADCRUMBS_HANDLE_WORD_OFFSET)?;
        if index == 0 {
            return Ok(());
        }
        outcome
            .text_indexes
            .try_reserve(1)
            .map_err(|_| MemoryError::Resource)?;
        outcome.text_indexes.push(Handle(
            u32::try_from(index).map_err(|_| MemoryError::Internal)?,
        ));
        self.clear_text_index(handle)
    }

    fn release_text_indexes(&mut self, outcome: &mut SweepOutcome) -> Result<(), MemoryError> {
        outcome.text_indexes.sort_unstable();
        outcome.text_indexes.dedup();
        for handle in &outcome.text_indexes {
            let position = self
                .blocks
                .binary_search_by_key(handle, |block| block.handle)
                .map_err(|_| MemoryError::Internal)?;
            let record = self.blocks.get(position).ok_or(MemoryError::Internal)?;
            if record.is_released() {
                continue;
            }
            let (physical, address) = self.release_record(position)?;
            note_released(&mut outcome.released, physical, address)?;
        }
        Ok(())
    }
}

fn note_released(
    released: &mut BTreeMap<usize, Vec<usize>>,
    physical: usize,
    address: usize,
) -> Result<(), MemoryError> {
    let class = released.entry(physical).or_default();
    class.try_reserve(1).map_err(|_| MemoryError::Resource)?;
    class.push(address);
    Ok(())
}
