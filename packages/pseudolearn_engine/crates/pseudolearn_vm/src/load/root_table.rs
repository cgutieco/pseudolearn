use super::invalid_bytecode;
use crate::VmTrap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RootTable {
    ranges: Vec<Option<(u32, u16)>>,
    entries: Vec<(u16, bool)>,
}

impl RootTable {
    pub(crate) fn from_positions(positions: Vec<Option<Vec<(u16, bool)>>>) -> Result<Self, VmTrap> {
        let mut ranges = Vec::with_capacity(positions.len());
        let mut entries = Vec::new();
        for slots in positions {
            match slots {
                Some(list) => {
                    let start = u32::try_from(entries.len()).map_err(|_| invalid_bytecode())?;
                    let count = u16::try_from(list.len()).map_err(|_| invalid_bytecode())?;
                    entries.extend(list);
                    ranges.push(Some((start, count)));
                }
                None => ranges.push(None),
            }
        }
        Ok(Self { ranges, entries })
    }

    pub(crate) fn get(&self, position: usize) -> Option<&[(u16, bool)]> {
        let (start, count) = (*self.ranges.get(position)?)?;
        let start = usize::try_from(start).ok()?;
        let end = start.checked_add(usize::from(count))?;
        self.entries.get(start..end)
    }
}
