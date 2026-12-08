#![forbid(unsafe_code)]

use pseudolearn_runtime::{
    CollectionPolicy, HeapTuning, MemoryError, MemoryOptions, ValueKind, heap_used_words, new_array,
};

#[test]
fn collection_growth_scales_threshold_and_saturates_on_overflow() -> Result<(), MemoryError> {
    let options = MemoryOptions {
        cells: 1_000_000,
        collection_minimum: 100,
        collection: CollectionPolicy::Automatic,
    };
    let mut scaled = HeapTuning {
        collection_growth: 4,
        bump_retreat: false,
    }
    .build_heap(options);
    let array = new_array(&mut scaled, ValueKind::Integer, &[200], &[])?;
    scaled.collect(&[array])?;
    let window = scaled.inline_window()?;
    assert!(window.room_threshold >= 800);

    let mut saturated = HeapTuning {
        collection_growth: u64::MAX,
        bump_retreat: false,
    }
    .build_heap(options);
    let kept = new_array(&mut saturated, ValueKind::Integer, &[10], &[])?;
    saturated.collect(&[kept])?;
    assert!(!saturated.needs_collection(1));
    Ok(())
}

#[test]
fn bump_retreat_reclaims_freed_tail_blocks_and_preserves_surviving_prefix()
-> Result<(), MemoryError> {
    let options = MemoryOptions {
        cells: 1_000_000,
        collection_minimum: 100,
        collection: CollectionPolicy::Automatic,
    };
    let mut heap = HeapTuning {
        collection_growth: 1,
        bump_retreat: true,
    }
    .build_heap(options);
    let prefix = new_array(&mut heap, ValueKind::Integer, &[16], &[])?;
    let after_prefix = heap_used_words(&heap);
    let _discarded = new_array(&mut heap, ValueKind::Integer, &[20_000], &[])?;
    assert!(heap_used_words(&heap) > after_prefix.saturating_add(10_000));
    heap.collect(&[prefix])?;
    assert_eq!(heap_used_words(&heap), after_prefix);
    heap.collect(&[])?;
    assert_eq!(heap_used_words(&heap), 1);
    Ok(())
}
