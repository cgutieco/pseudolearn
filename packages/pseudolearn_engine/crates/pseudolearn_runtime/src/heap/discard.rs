use super::Heap;
use crate::MemoryError;
use pseudolearn_abi::Handle;

const AUXILIARY_SHAPE_TAG: u32 = u32::MAX;

impl Heap {
    pub(crate) fn discard_auxiliary(&mut self, handle: Handle) -> Result<(), MemoryError> {
        if handle.is_absent() {
            return Ok(());
        }
        if self.header(handle)?.shape_tag != AUXILIARY_SHAPE_TAG || self.is_literal(handle)? {
            return Err(MemoryError::Internal);
        }
        let index = self
            .blocks
            .binary_search_by_key(&handle, |block| block.handle)
            .map_err(|_| MemoryError::Internal)?;
        let record = *self.blocks.get(index).ok_or(MemoryError::Internal)?;
        if record.is_released() {
            return Err(MemoryError::Internal);
        }
        let physical = usize::try_from(record.physical).map_err(|_| MemoryError::Internal)?;
        let address = usize::try_from(handle.0).map_err(|_| MemoryError::Internal)?;
        if self.free.release_one(physical, address)? {
            self.release_record(index)?;
        }
        Ok(())
    }
}
