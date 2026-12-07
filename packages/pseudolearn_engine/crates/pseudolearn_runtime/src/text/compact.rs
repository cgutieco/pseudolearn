use crate::{Heap, MemoryError};
use pseudolearn_abi::Handle;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextCompaction {
    pub ranges: Vec<(usize, usize, usize)>,
    pub previous_length: usize,
    pub current_length: usize,
}

impl Heap {
    pub fn compact_text(&mut self) -> Result<TextCompaction, MemoryError> {
        let live_texts = self.retain_texts()?;
        self.compact_text_handles(&live_texts)
    }

    pub(crate) fn compact_text_handles(
        &mut self,
        handles: &[Handle],
    ) -> Result<TextCompaction, MemoryError> {
        let previous_length = self.arena.text.len();
        let merged = self.merged_ranges(handles)?;
        let ranges = if merged == [(0, previous_length)] {
            vec![(0, previous_length, 0)]
        } else {
            let ranges = self.move_ranges(&merged)?;
            self.relocate_headers(handles, &ranges)?;
            ranges
        };
        let current_length = ranges.last().map_or(0, |(start, end, target)| {
            target.saturating_add(end.saturating_sub(*start))
        });
        self.arena.text.truncate(current_length);
        Ok(TextCompaction {
            ranges,
            previous_length,
            current_length,
        })
    }

    fn merged_ranges(&self, handles: &[Handle]) -> Result<Vec<(usize, usize)>, MemoryError> {
        let mut intervals = handles
            .iter()
            .map(|handle| self.text_range(*handle))
            .collect::<Result<Vec<_>, _>>()?;
        intervals.sort_unstable();
        let mut merged: Vec<(usize, usize)> = Vec::new();
        for (start, end) in intervals {
            if let Some(last) = merged.last_mut()
                && start <= last.1
            {
                last.1 = last.1.max(end);
            } else {
                merged.push((start, end));
            }
        }
        Ok(merged)
    }

    fn text_range(&self, handle: Handle) -> Result<(usize, usize), MemoryError> {
        let start = usize::try_from(self.word(handle, 2)?).map_err(|_| MemoryError::Internal)?;
        let length = usize::try_from(self.word(handle, 3)?).map_err(|_| MemoryError::Internal)?;
        Ok((
            start,
            start.checked_add(length).ok_or(MemoryError::Internal)?,
        ))
    }

    fn move_ranges(
        &mut self,
        merged: &[(usize, usize)],
    ) -> Result<Vec<(usize, usize, usize)>, MemoryError> {
        if merged
            .iter()
            .any(|(start, end)| self.arena.text.get(*start..*end).is_none())
        {
            return Err(MemoryError::Internal);
        }
        let mut ranges = Vec::new();
        ranges
            .try_reserve_exact(merged.len())
            .map_err(|_| MemoryError::Resource)?;
        let mut bytes = std::mem::take(&mut self.arena.text).into_bytes();
        let mut target = 0_usize;
        for (start, end) in merged {
            bytes.copy_within(*start..*end, target);
            ranges.push((*start, *end, target));
            target = target
                .checked_add(end.saturating_sub(*start))
                .ok_or(MemoryError::Internal)?;
        }
        bytes.truncate(target);
        self.arena.text = String::from_utf8(bytes).map_err(|_| MemoryError::Internal)?;
        Ok(ranges)
    }

    fn relocate_headers(
        &mut self,
        handles: &[Handle],
        ranges: &[(usize, usize, usize)],
    ) -> Result<(), MemoryError> {
        for handle in handles {
            let (start, end) = self.text_range(*handle)?;
            let position = ranges
                .partition_point(|(old, _, _)| *old <= start)
                .checked_sub(1)
                .ok_or(MemoryError::Internal)?;
            let (old, limit, target) = ranges.get(position).ok_or(MemoryError::Internal)?;
            if end > *limit {
                return Err(MemoryError::Internal);
            }
            let moved = target
                .checked_add(start.saturating_sub(*old))
                .ok_or(MemoryError::Internal)?;
            self.store(
                *handle,
                2,
                u64::try_from(moved).map_err(|_| MemoryError::Internal)?,
            )?;
        }
        Ok(())
    }
}
