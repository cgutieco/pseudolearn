use super::Heap;
use crate::MemoryError;
use pseudolearn_abi::Handle;

pub(crate) const RELEASED_CELLS: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BlockRecord {
    pub handle: Handle,
    pub physical: u32,
    pub cells: u64,
}

impl BlockRecord {
    pub(crate) fn is_released(&self) -> bool {
        self.cells == RELEASED_CELLS
    }
}

impl Heap {
    pub(crate) fn block(&self, handle: Handle) -> Result<BlockRecord, MemoryError> {
        self.blocks
            .binary_search_by_key(&handle, |block| block.handle)
            .ok()
            .and_then(|index| self.blocks.get(index).copied())
            .filter(|block| !block.is_released())
            .ok_or(MemoryError::Internal)
    }

    pub(crate) fn add_block(&mut self, block: BlockRecord) -> Result<(), MemoryError> {
        if block.is_released() {
            return Err(MemoryError::Resource);
        }
        if self
            .blocks
            .last()
            .is_none_or(|last| last.handle < block.handle)
        {
            self.blocks
                .try_reserve(1)
                .map_err(|_| MemoryError::Resource)?;
            self.blocks.push(block);
            return Ok(());
        }
        let index = self
            .blocks
            .binary_search_by_key(&block.handle, |entry| entry.handle)
            .map_err(|_| MemoryError::Internal)?;
        let slot = self.blocks.get_mut(index).ok_or(MemoryError::Internal)?;
        if !slot.is_released() || slot.physical != block.physical {
            return Err(MemoryError::Internal);
        }
        *slot = block;
        Ok(())
    }

    pub(crate) fn release_record(&mut self, index: usize) -> Result<(usize, usize), MemoryError> {
        let slot = self.blocks.get_mut(index).ok_or(MemoryError::Internal)?;
        if slot.is_released() {
            return Err(MemoryError::Internal);
        }
        slot.cells = RELEASED_CELLS;
        let block = *slot;
        self.store(block.handle, 0, 0)?;
        let physical = usize::try_from(block.physical).map_err(|_| MemoryError::Internal)?;
        let address = usize::try_from(block.handle.0).map_err(|_| MemoryError::Internal)?;
        Ok((physical, address))
    }

    pub(crate) fn live_blocks(&self) -> impl Iterator<Item = &BlockRecord> {
        self.blocks.iter().filter(|block| !block.is_released())
    }
}
