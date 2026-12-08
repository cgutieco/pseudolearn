use crate::MemoryError;
use std::collections::BTreeMap;

const SHARED_SIZE_BIT: usize = 63;
const IMMEDIATE_CLASS_LIMIT: usize = 64;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct FreeLists {
    classes: BTreeMap<usize, Vec<usize>>,
    small_mask: u64,
    large_classes: usize,
}

impl FreeLists {
    pub(crate) fn take_lowest(&mut self, physical: usize) -> Option<usize> {
        let class = self.classes.get_mut(&physical)?;
        let address = class.pop();
        if class.is_empty() {
            self.classes.remove(&physical);
            self.forget_class(physical);
        }
        address
    }

    pub(crate) fn merge_released(
        &mut self,
        released: BTreeMap<usize, Vec<usize>>,
    ) -> Result<(), MemoryError> {
        for (physical, mut addresses) in released {
            if addresses.is_empty() {
                continue;
            }
            addresses.sort_unstable();
            match self.classes.get_mut(&physical) {
                Some(existing) => merge_class(existing, &addresses)?,
                None => {
                    ensure_strictly_ascending(&addresses)?;
                    addresses.reverse();
                    self.classes.insert(physical, addresses);
                    self.note_class(physical);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn release_one(
        &mut self,
        physical: usize,
        address: usize,
    ) -> Result<bool, MemoryError> {
        let Some(class) = self.classes.get_mut(&physical) else {
            let mut fresh = Vec::new();
            fresh
                .try_reserve_exact(1)
                .map_err(|_| MemoryError::Resource)?;
            fresh.push(address);
            self.classes.insert(physical, fresh);
            self.note_class(physical);
            return Ok(true);
        };
        let position = class.partition_point(|listed| *listed > address);
        if class.get(position) == Some(&address) {
            return Err(MemoryError::Internal);
        }
        if position < class.len() && class.len() >= IMMEDIATE_CLASS_LIMIT {
            return Ok(false);
        }
        class.try_reserve(1).map_err(|_| MemoryError::Resource)?;
        class.insert(position, address);
        Ok(true)
    }

    pub(crate) fn mask(&self) -> u64 {
        let shared = u64::from(self.large_classes > 0).wrapping_shl(63);
        self.small_mask | shared
    }

    pub(crate) fn classes(&self) -> &BTreeMap<usize, Vec<usize>> {
        &self.classes
    }

    pub(crate) fn classes_mut(&mut self) -> &mut BTreeMap<usize, Vec<usize>> {
        &mut self.classes
    }

    pub(crate) fn rebuild(&mut self) {
        self.classes.retain(|_, addresses| !addresses.is_empty());
        let (small_mask, large_classes) =
            self.classes
                .keys()
                .fold((0_u64, 0_usize), |(mask, large), physical| {
                    if *physical >= SHARED_SIZE_BIT {
                        (mask, large.saturating_add(1))
                    } else {
                        (mask | size_bit(*physical), large)
                    }
                });
        self.small_mask = small_mask;
        self.large_classes = large_classes;
    }

    pub(crate) fn truncate_above(&mut self, limit: usize) {
        for addresses in self.classes.values_mut() {
            addresses.retain(|address| *address < limit);
        }
        self.rebuild();
    }

    fn note_class(&mut self, physical: usize) {
        if physical >= SHARED_SIZE_BIT {
            self.large_classes = self.large_classes.saturating_add(1);
        } else {
            self.small_mask |= size_bit(physical);
        }
    }

    fn forget_class(&mut self, physical: usize) {
        if physical >= SHARED_SIZE_BIT {
            self.large_classes = self.large_classes.saturating_sub(1);
        } else {
            self.small_mask &= !size_bit(physical);
        }
    }
}

fn size_bit(physical: usize) -> u64 {
    1_u64.wrapping_shl(u32::try_from(physical).unwrap_or(0))
}

fn ensure_strictly_ascending(addresses: &[usize]) -> Result<(), MemoryError> {
    if addresses.windows(2).all(|pair| pair.first() < pair.get(1)) {
        Ok(())
    } else {
        Err(MemoryError::Internal)
    }
}

fn merge_class(existing: &mut Vec<usize>, ascending: &[usize]) -> Result<(), MemoryError> {
    ensure_strictly_ascending(ascending)?;
    let mut merged = Vec::new();
    merged
        .try_reserve_exact(existing.len().saturating_add(ascending.len()))
        .map_err(|_| MemoryError::Resource)?;
    let mut fresh = ascending.iter().rev().copied().peekable();
    for address in existing.iter().copied() {
        while let Some(candidate) = fresh.next_if(|candidate| *candidate >= address) {
            if candidate == address {
                return Err(MemoryError::Internal);
            }
            merged.push(candidate);
        }
        merged.push(address);
    }
    merged.extend(fresh);
    *existing = merged;
    Ok(())
}
