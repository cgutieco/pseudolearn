use super::capacity::{doubled, entry_ceiling, minimum_index_capacity};
use crate::{DictionaryKeyKind, DictionaryLayout, Heap, MemoryError, MemoryOptions, VectorLayout};

fn layout(scalar_words: u32, reference_words: u32) -> DictionaryLayout {
    DictionaryLayout {
        key: DictionaryKeyKind::Integer,
        value: VectorLayout {
            scalar_words,
            reference_words,
            type_identity: 0,
        },
    }
}

fn heap(cells: u64) -> Heap {
    Heap::new(MemoryOptions {
        cells,
        ..MemoryOptions::default()
    })
}

#[test]
fn ceiling_is_the_largest_entry_count_whose_exact_storage_fits() -> Result<(), MemoryError> {
    assert_eq!(entry_ceiling(&heap(64), layout(1, 0), 8)?, 12);
    assert_eq!(entry_ceiling(&heap(64), layout(1, 0), 16)?, 12);
    assert_eq!(entry_ceiling(&heap(63), layout(1, 0), 8)?, 11);
    assert_eq!(entry_ceiling(&heap(65_536), layout(1, 0), 8)?, 12_288);
    assert_eq!(entry_ceiling(&heap(1 << 22), layout(2, 2), 8)?, 449_389);
    Ok(())
}

#[test]
fn ceiling_respects_an_index_already_larger_than_needed() -> Result<(), MemoryError> {
    assert_eq!(entry_ceiling(&heap(64), layout(1, 0), 32)?, 8);
    assert_eq!(entry_ceiling(&heap(64), layout(1, 0), 64)?, 0);
    Ok(())
}

#[test]
fn ceiling_is_zero_when_not_even_the_minimum_index_fits() -> Result<(), MemoryError> {
    assert_eq!(entry_ceiling(&heap(0), layout(1, 0), 0)?, 0);
    assert_eq!(entry_ceiling(&heap(11), layout(1, 0), 8)?, 0);
    assert_eq!(entry_ceiling(&heap(12), layout(1, 0), 8)?, 1);
    Ok(())
}

#[test]
fn ceiling_stays_within_the_u32_bounds_for_unbounded_budgets() -> Result<(), MemoryError> {
    let ceiling = entry_ceiling(&heap(u64::MAX), layout(0, 0), 8)?;
    assert_eq!(ceiling, 805_306_368);
    assert!(
        layout(0, 0)
            .storage_words(ceiling, 1 << 30)
            .is_some_and(|words| words <= u64::from(u32::MAX))
    );
    Ok(())
}

#[test]
fn doubling_starts_at_one_and_never_overflows() {
    assert_eq!(doubled(0), 1);
    assert_eq!(doubled(1), 2);
    assert_eq!(doubled(6_144), 12_288);
    assert_eq!(doubled(u32::MAX), 8_589_934_590);
}

#[test]
fn minimum_index_depends_only_on_the_entry_count() -> Result<(), MemoryError> {
    assert_eq!(minimum_index_capacity(0)?, 8);
    assert_eq!(minimum_index_capacity(6)?, 8);
    assert_eq!(minimum_index_capacity(7)?, 16);
    assert_eq!(minimum_index_capacity(12)?, 16);
    assert_eq!(minimum_index_capacity(13)?, 32);
    assert_eq!(minimum_index_capacity(1_610_612_736)?, 1 << 31);
    assert_eq!(
        minimum_index_capacity(1_610_612_737),
        Err(MemoryError::CollectionLimit)
    );
    assert_eq!(
        minimum_index_capacity(u32::MAX),
        Err(MemoryError::CollectionLimit)
    );
    Ok(())
}
