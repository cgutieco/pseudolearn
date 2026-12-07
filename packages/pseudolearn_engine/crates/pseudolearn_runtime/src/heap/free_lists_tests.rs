use super::FreeLists;
use crate::MemoryError;
use std::collections::{BTreeMap, BTreeSet};

const SIZES: [usize; 10] = [0, 1, 2, 5, 17, 62, 63, 64, 100, 4_096];
const ADDRESS_SPACE: usize = 600;
const SHARED_BIT: u64 = 1_u64 << 63;

type Model = BTreeMap<usize, BTreeSet<usize>>;

struct LinearCongruential {
    state: u64,
}

impl LinearCongruential {
    fn next_below(&mut self, bound: usize) -> usize {
        self.state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let high = usize::try_from(self.state.wrapping_shr(33)).unwrap_or(0);
        high.checked_rem(bound).unwrap_or(0)
    }

    fn size(&mut self) -> usize {
        SIZES
            .get(self.next_below(SIZES.len()))
            .copied()
            .unwrap_or(1)
    }
}

fn walked_mask(classes: &BTreeMap<usize, Vec<usize>>) -> u64 {
    classes
        .iter()
        .filter(|(_, addresses)| !addresses.is_empty())
        .fold(0, |mask, (physical, _)| {
            let bit = u32::try_from((*physical).min(63)).unwrap_or(63);
            mask | 1_u64.wrapping_shl(bit)
        })
}

fn released(entries: &[(usize, &[usize])]) -> BTreeMap<usize, Vec<usize>> {
    entries
        .iter()
        .map(|(physical, addresses)| (*physical, addresses.to_vec()))
        .collect()
}

fn listed(lists: &FreeLists, physical: usize) -> Option<Vec<usize>> {
    lists.classes().get(&physical).cloned()
}

fn assert_matches_model(lists: &FreeLists, model: &Model) {
    assert_eq!(lists.mask(), walked_mask(lists.classes()));
    let expected: BTreeMap<usize, Vec<usize>> = model
        .iter()
        .map(|(physical, addresses)| (*physical, addresses.iter().rev().copied().collect()))
        .collect();
    assert_eq!(lists.classes(), &expected);
}

fn random_release(
    random: &mut LinearCongruential,
    model: &mut Model,
) -> BTreeMap<usize, Vec<usize>> {
    let mut batch: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for _ in 0..random.next_below(2).saturating_add(1) {
        let physical = random.size();
        for _ in 0..random.next_below(3) {
            let address = random.next_below(ADDRESS_SPACE);
            if model
                .values()
                .all(|addresses| !addresses.contains(&address))
            {
                model.entry(physical).or_default().insert(address);
                batch.entry(physical).or_default().push(address);
            }
        }
    }
    batch
}

fn take_model_lowest(model: &mut Model, physical: usize) -> Option<usize> {
    let class = model.get_mut(&physical)?;
    let lowest = class.pop_first();
    if class.is_empty() {
        model.remove(&physical);
    }
    lowest
}

#[test]
fn incremental_mask_matches_walked_mask_across_random_operations() -> Result<(), MemoryError> {
    let mut random = LinearCongruential { state: 0x5EED_CAFE };
    let mut lists = FreeLists::default();
    let mut model = Model::new();
    let mut emptied_after_take = 0_usize;
    for _ in 0..4_000 {
        if random.next_below(3) == 0 {
            let batch = random_release(&mut random, &mut model);
            lists.merge_released(batch)?;
        } else {
            let physical = random.size();
            let expected = take_model_lowest(&mut model, physical);
            assert_eq!(lists.take_lowest(physical), expected);
            emptied_after_take = emptied_after_take.saturating_add(usize::from(
                expected.is_some() && !lists.classes().contains_key(&physical),
            ));
        }
        assert_matches_model(&lists, &model);
    }
    assert!(emptied_after_take > 0);
    Ok(())
}

#[test]
fn take_lowest_returns_minimum_address_of_its_class() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(8, &[40, 10, 30, 20])]))?;
    assert_eq!(lists.take_lowest(8), Some(10));
    assert_eq!(lists.take_lowest(8), Some(20));
    assert_eq!(listed(&lists, 8), Some(vec![40, 30]));
    Ok(())
}

#[test]
fn take_lowest_on_missing_class_returns_none_and_keeps_mask() -> Result<(), MemoryError> {
    let mut empty = FreeLists::default();
    assert_eq!(empty.take_lowest(4), None);
    assert_eq!(empty.mask(), 0);
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(4, &[12]), (70, &[3])]))?;
    let before = lists.clone();
    assert_eq!(lists.take_lowest(5), None);
    assert_eq!(lists.take_lowest(63), None);
    assert_eq!(lists, before);
    assert_eq!(lists.mask(), (1_u64 << 4) | SHARED_BIT);
    Ok(())
}

#[test]
fn rebuild_recomputes_mask_and_prunes_empty_classes() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(2, &[8]), (9, &[1])]))?;
    lists.classes_mut().insert(3, Vec::new());
    lists.classes_mut().insert(70, vec![9, 4]);
    lists.classes_mut().remove(&9);
    assert_ne!(lists.mask(), walked_mask(lists.classes()));
    lists.rebuild();
    assert_eq!(lists.mask(), walked_mask(lists.classes()));
    assert_eq!(lists.mask(), (1_u64 << 2) | SHARED_BIT);
    assert!(!lists.classes().contains_key(&3));
    assert_eq!(lists.take_lowest(70), Some(4));
    assert_eq!(lists.take_lowest(70), Some(9));
    assert_eq!(lists.mask(), 1_u64 << 2);
    Ok(())
}

#[test]
fn rebuild_of_only_empty_classes_yields_zero_mask() {
    let mut lists = FreeLists::default();
    lists.classes_mut().insert(1, Vec::new());
    lists.classes_mut().insert(200, Vec::new());
    lists.rebuild();
    assert!(lists.classes().is_empty());
    assert_eq!(lists.mask(), 0);
    assert_eq!(lists, FreeLists::default());
}

#[test]
fn emptying_last_large_class_clears_shared_bit() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(62, &[5]), (63, &[10])]))?;
    assert_eq!(lists.mask(), (1_u64 << 62) | SHARED_BIT);
    assert_eq!(lists.take_lowest(63), Some(10));
    assert_eq!(lists.mask(), 1_u64 << 62);
    assert_eq!(lists.take_lowest(62), Some(5));
    assert_eq!(lists.mask(), 0);
    Ok(())
}

#[test]
fn emptying_one_of_two_large_classes_keeps_shared_bit() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(63, &[10]), (200, &[20])]))?;
    assert_eq!(lists.take_lowest(200), Some(20));
    assert_eq!(lists.mask(), SHARED_BIT);
    lists.merge_released(released(&[(1_000, &[30])]))?;
    assert_eq!(lists.take_lowest(63), Some(10));
    assert_eq!(lists.mask(), SHARED_BIT);
    assert_eq!(lists.take_lowest(1_000), Some(30));
    assert_eq!(lists.mask(), 0);
    Ok(())
}

#[test]
fn merge_into_existing_class_keeps_descending_order() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(8, &[30, 10, 50])]))?;
    assert_eq!(listed(&lists, 8), Some(vec![50, 30, 10]));
    lists.merge_released(released(&[(8, &[40, 20, 60, 5])]))?;
    assert_eq!(listed(&lists, 8), Some(vec![60, 50, 40, 30, 20, 10, 5]));
    assert_eq!(lists.take_lowest(8), Some(5));
    assert_eq!(lists.mask(), 1_u64 << 8);
    Ok(())
}

#[test]
fn merge_around_single_lower_and_higher_addresses() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(3, &[20])]))?;
    lists.merge_released(released(&[(3, &[30, 10])]))?;
    assert_eq!(listed(&lists, 3), Some(vec![30, 20, 10]));
    lists.merge_released(released(&[(3, &[1, 5])]))?;
    assert_eq!(listed(&lists, 3), Some(vec![30, 20, 10, 5, 1]));
    lists.merge_released(released(&[(3, &[500, 200])]))?;
    assert_eq!(listed(&lists, 3), Some(vec![500, 200, 30, 20, 10, 5, 1]));
    assert_eq!(lists.take_lowest(3), Some(1));
    Ok(())
}

#[test]
fn merge_into_new_class_sets_its_bit() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(6, &[9, 3, 7])]))?;
    assert_eq!(listed(&lists, 6), Some(vec![9, 7, 3]));
    assert_eq!(lists.mask(), 1_u64 << 6);
    assert_eq!(lists.mask(), walked_mask(lists.classes()));
    Ok(())
}

#[test]
fn merge_ignores_empty_input_vectors() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(4, &[]), (90, &[])]))?;
    assert_eq!(lists, FreeLists::default());
    lists.merge_released(released(&[(2, &[11])]))?;
    let before = lists.clone();
    lists.merge_released(released(&[(2, &[]), (5, &[])]))?;
    lists.merge_released(BTreeMap::new())?;
    assert_eq!(lists, before);
    Ok(())
}

#[test]
fn duplicate_inside_new_class_input_is_internal_error() {
    let mut lists = FreeLists::default();
    let outcome = lists.merge_released(released(&[(7, &[4, 9, 4])]));
    assert_eq!(outcome, Err(MemoryError::Internal));
    assert_eq!(listed(&lists, 7), None);
}

#[test]
fn duplicate_inside_input_for_existing_class_is_internal_error() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(7, &[100])]))?;
    let outcome = lists.merge_released(released(&[(7, &[12, 12])]));
    assert_eq!(outcome, Err(MemoryError::Internal));
    assert_eq!(listed(&lists, 7), Some(vec![100]));
    Ok(())
}

#[test]
fn duplicate_against_existing_list_is_internal_error() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(7, &[10, 30, 50])]))?;
    for duplicate in [10, 30, 50] {
        let outcome = lists.merge_released(released(&[(7, &[20, duplicate])]));
        assert_eq!(outcome, Err(MemoryError::Internal));
        assert_eq!(listed(&lists, 7), Some(vec![50, 30, 10]));
    }
    Ok(())
}

#[test]
fn release_one_keeps_descending_order_and_mask() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    assert_eq!(lists.release_one(8, 20), Ok(true));
    assert_eq!(lists.release_one(8, 10), Ok(true));
    assert_eq!(lists.release_one(8, 30), Ok(true));
    assert_eq!(lists.release_one(70, 5), Ok(true));
    assert_eq!(listed(&lists, 8), Some(vec![30, 20, 10]));
    assert_eq!(lists.mask(), walked_mask(lists.classes()));
    assert_eq!(lists.take_lowest(8), Some(10));
    Ok(())
}

#[test]
fn release_one_rejects_an_address_already_listed() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    lists.merge_released(released(&[(8, &[10, 20])]))?;
    assert_eq!(lists.release_one(8, 20), Err(MemoryError::Internal));
    assert_eq!(listed(&lists, 8), Some(vec![20, 10]));
    Ok(())
}

#[test]
fn release_one_declines_a_middle_insertion_into_a_crowded_class() -> Result<(), MemoryError> {
    let mut lists = FreeLists::default();
    let crowded: Vec<usize> = (1..=64_usize).map(|step| step.saturating_mul(10)).collect();
    lists.merge_released(BTreeMap::from([(8, crowded)]))?;
    let before = lists.clone();
    assert_eq!(lists.release_one(8, 1_000), Ok(false));
    assert_eq!(lists.release_one(8, 15), Ok(false));
    assert_eq!(lists, before);
    assert_eq!(lists.release_one(8, 5), Ok(true));
    assert_eq!(lists.take_lowest(8), Some(5));
    Ok(())
}
