use super::{dictionary_remove, dictionary_set};
use crate::collection::{self, buffer};
use crate::{
    CollectionWords, DictionaryKeyKind, DictionaryLayout, Handle, Heap, MemoryError, MemoryOptions,
    VectorLayout,
};
use pseudolearn_abi::dictionary_layout::{
    DICTIONARY_INDEX_CAPACITY_OFFSET, DICTIONARY_KEYS_OFFSET, DICTIONARY_USED_OFFSET,
};

fn integer_dictionary(cells: u64) -> Result<(Heap, Handle), MemoryError> {
    let mut heap = Heap::new(MemoryOptions {
        cells,
        ..MemoryOptions::default()
    });
    let layout = DictionaryLayout {
        key: DictionaryKeyKind::Integer,
        value: VectorLayout {
            scalar_words: 1,
            reference_words: 0,
            type_identity: 0,
        },
    };
    let handle = crate::new_dictionary(&mut heap, layout, &[])?;
    Ok((heap, handle))
}

fn insert(heap: &mut Heap, handle: Handle, key: u64) -> Result<(), MemoryError> {
    let value = CollectionWords {
        scalars: vec![key],
        references: vec![],
    };
    dictionary_set(heap, handle, (key, value), &[handle])
}

#[test]
fn growth_jumps_once_to_the_largest_fitting_capacity() -> Result<(), MemoryError> {
    let (mut heap, handle) = integer_dictionary(64)?;
    let mut capacities = Vec::new();
    for key in 0..12 {
        insert(&mut heap, handle, key)?;
        capacities.push(collection::capacity(&heap, handle)?);
    }
    assert_eq!(capacities, [1, 2, 4, 4, 8, 8, 8, 8, 12, 12, 12, 12]);
    assert_eq!(
        insert(&mut heap, handle, 12),
        Err(MemoryError::CollectionLimit)
    );
    assert_eq!(collection::capacity(&heap, handle)?, 12);
    Ok(())
}

#[test]
fn inserts_past_the_doubling_point_do_not_rebuild() -> Result<(), MemoryError> {
    let (mut heap, handle) = integer_dictionary(65_536)?;
    for key in 0..8_193 {
        insert(&mut heap, handle, key)?;
    }
    let keys = buffer(&heap, handle, DICTIONARY_KEYS_OFFSET)?;
    let used = heap.used;
    for key in 8_193..12_288 {
        insert(&mut heap, handle, key)?;
    }
    assert_eq!(buffer(&heap, handle, DICTIONARY_KEYS_OFFSET)?, keys);
    assert_eq!(heap.used, used);
    assert_eq!(
        insert(&mut heap, handle, 12_288),
        Err(MemoryError::CollectionLimit)
    );
    Ok(())
}

#[test]
fn replaced_buffers_return_to_the_free_lists_at_commit() -> Result<(), MemoryError> {
    let (mut heap, handle) = integer_dictionary(1 << 22)?;
    insert(&mut heap, handle, 0)?;
    let replaced = buffer(&heap, handle, DICTIONARY_KEYS_OFFSET)?;
    let physical =
        usize::try_from(heap.block(replaced)?.physical).map_err(|_| MemoryError::Internal)?;
    insert(&mut heap, handle, 1)?;
    assert_ne!(buffer(&heap, handle, DICTIONARY_KEYS_OFFSET)?, replaced);
    assert_eq!(heap.block(replaced), Err(MemoryError::Internal));
    assert!(
        heap.free
            .classes()
            .get(&physical)
            .is_some_and(|addresses| addresses.contains(&usize::try_from(replaced.0).unwrap_or(0)))
    );
    Ok(())
}

#[test]
fn repeated_compactions_reuse_the_released_buffers() -> Result<(), MemoryError> {
    let (mut heap, handle) = integer_dictionary(1 << 22)?;
    for key in 0..64 {
        insert(&mut heap, handle, key)?;
    }
    for key in 0..17 {
        dictionary_remove(&mut heap, handle, key)?;
    }
    let used = heap.used;
    for key in 64..81 {
        insert(&mut heap, handle, key)?;
    }
    for key in 17..34 {
        dictionary_remove(&mut heap, handle, key)?;
    }
    assert_eq!(heap.used, used);
    assert_eq!(collection::collection_length(&heap, handle)?, 47);
    Ok(())
}

fn shape(heap: &Heap, handle: Handle) -> Result<[u32; 4], MemoryError> {
    Ok([
        collection::collection_length(heap, handle)?,
        collection::number(heap, handle, DICTIONARY_USED_OFFSET)?,
        collection::capacity(heap, handle)?,
        collection::number(heap, handle, DICTIONARY_INDEX_CAPACITY_OFFSET)?,
    ])
}

#[test]
fn deletion_holes_compact_with_the_minimum_index() -> Result<(), MemoryError> {
    let (mut heap, handle) = integer_dictionary(64)?;
    for key in 0..12 {
        insert(&mut heap, handle, key)?;
    }
    dictionary_remove(&mut heap, handle, 0)?;
    assert_eq!(shape(&heap, handle)?, [11, 12, 12, 16]);
    insert(&mut heap, handle, 12)?;
    assert_eq!(shape(&heap, handle)?, [12, 12, 12, 16]);
    Ok(())
}

#[test]
fn an_oversized_index_shrinks_instead_of_advancing_the_limit() -> Result<(), MemoryError> {
    let (mut heap, handle) = integer_dictionary(72)?;
    for key in 0..12 {
        insert(&mut heap, handle, key)?;
    }
    for key in 0..3 {
        dictionary_remove(&mut heap, handle, key)?;
    }
    insert(&mut heap, handle, 12)?;
    assert_eq!(shape(&heap, handle)?, [10, 10, 10, 32]);
    insert(&mut heap, handle, 13)?;
    assert_eq!(shape(&heap, handle)?, [11, 11, 12, 16]);
    insert(&mut heap, handle, 14)?;
    assert_eq!(
        insert(&mut heap, handle, 15),
        Err(MemoryError::CollectionLimit)
    );
    Ok(())
}

#[test]
fn rotation_at_the_ceiling_keeps_the_heap_bounded() -> Result<(), MemoryError> {
    let (mut heap, handle) = integer_dictionary(65_536)?;
    for key in 0..12_287 {
        insert(&mut heap, handle, key)?;
    }
    let rotate = |heap: &mut Heap, key: u64| -> Result<(), MemoryError> {
        dictionary_remove(heap, handle, key)?;
        insert(heap, handle, key.saturating_add(12_287))
    };
    for key in 0..4 {
        rotate(&mut heap, key)?;
    }
    let used = heap.used;
    for key in 4..200 {
        rotate(&mut heap, key)?;
    }
    assert_eq!(heap.used, used);
    assert_eq!(shape(&heap, handle)?, [12_287, 12_287, 12_288, 16_384]);
    Ok(())
}
