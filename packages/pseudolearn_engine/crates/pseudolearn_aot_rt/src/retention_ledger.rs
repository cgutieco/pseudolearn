use crate::trap::Trap;
use pseudolearn_abi::Handle;
use pseudolearn_runtime::MemoryError;

#[derive(Clone, Debug, Default)]
pub(crate) struct RetentionLedger {
    entries: Vec<(u32, u32)>,
}

impl RetentionLedger {
    pub(crate) fn retain(&mut self, owner: u32, handle: u32) -> Result<(), Trap> {
        if handle == 0 {
            return Ok(());
        }
        self.entries
            .try_reserve(1)
            .map_err(|_| Trap::from(MemoryError::Resource))?;
        self.entries.push((owner, handle));
        Ok(())
    }

    pub(crate) fn release_from(&mut self, base: usize) {
        self.entries
            .retain(|(owner, _)| usize::try_from(*owner).unwrap_or(usize::MAX) < base);
    }

    pub(crate) fn handles(&self) -> impl Iterator<Item = Handle> + '_ {
        self.entries.iter().map(|(_, handle)| Handle(*handle))
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
#[path = "retention_ledger_tests.rs"]
mod tests;
