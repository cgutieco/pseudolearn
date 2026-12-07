use pseudolearn_runtime::{
    CollectionWords, DictionaryKeyKind, DictionaryLayout, Handle, Heap, MemoryError, MemoryOptions,
    VectorLayout, collection_length, collection_version, dictionary_find, dictionary_next,
    dictionary_remove, dictionary_set, new_dictionary,
};

fn filled(cells: u64, entries: u64) -> Result<(Heap, Handle), MemoryError> {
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
    let handle = new_dictionary(&mut heap, layout, &[])?;
    for key in 0..entries {
        insert(&mut heap, handle, key)?;
    }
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
fn exact_storage_bounds_the_entry_count() -> Result<(), MemoryError> {
    for (cells, ceiling) in [(64, 12), (63, 11), (65_536, 12_288)] {
        let (mut heap, handle) = filled(cells, ceiling)?;
        assert_eq!(
            insert(&mut heap, handle, ceiling),
            Err(MemoryError::CollectionLimit)
        );
    }
    Ok(())
}

#[test]
fn failed_insertion_leaves_the_dictionary_unchanged() -> Result<(), MemoryError> {
    let (mut heap, handle) = filled(64, 12)?;
    let version = collection_version(&heap, handle)?;
    assert_eq!(
        insert(&mut heap, handle, 99),
        Err(MemoryError::CollectionLimit)
    );
    assert_eq!(collection_length(&heap, handle)?, 12);
    assert_eq!(collection_version(&heap, handle)?, version);
    for key in 0..12 {
        assert_eq!(
            dictionary_find(&heap, handle, key)?.map(|value| value.scalars),
            Some(vec![key])
        );
    }
    assert_eq!(dictionary_find(&heap, handle, 99)?, None);
    Ok(())
}

#[test]
fn replacing_at_the_ceiling_needs_no_storage() -> Result<(), MemoryError> {
    let (mut heap, handle) = filled(64, 12)?;
    let value = CollectionWords {
        scalars: vec![7],
        references: vec![],
    };
    dictionary_set(&mut heap, handle, (11, value), &[handle])?;
    assert_eq!(
        dictionary_find(&heap, handle, 11)?.map(|value| value.scalars),
        Some(vec![7])
    );
    Ok(())
}

#[test]
fn a_budget_below_the_minimum_index_rejects_the_first_entry() -> Result<(), MemoryError> {
    let (mut heap, handle) = filled(11, 0)?;
    assert_eq!(
        insert(&mut heap, handle, 0),
        Err(MemoryError::CollectionLimit)
    );
    assert_eq!(collection_length(&heap, handle)?, 0);
    Ok(())
}

fn keys(heap: &Heap, handle: Handle) -> Result<Vec<u64>, MemoryError> {
    let mut keys = Vec::new();
    let mut cursor = 0;
    while let Some((next, key, _)) = dictionary_next(heap, handle, cursor)? {
        keys.push(key);
        cursor = next;
    }
    Ok(keys)
}

#[test]
fn deletion_holes_do_not_advance_the_limit() -> Result<(), MemoryError> {
    let (mut heap, handle) = filled(64, 12)?;
    assert!(dictionary_remove(&mut heap, handle, 0)?.is_some());
    insert(&mut heap, handle, 12)?;
    assert_eq!(collection_length(&heap, handle)?, 12);
    assert_eq!(keys(&heap, handle)?, (1..=12).collect::<Vec<_>>());
    assert_eq!(
        insert(&mut heap, handle, 13),
        Err(MemoryError::CollectionLimit)
    );
    Ok(())
}

#[test]
fn refilling_after_compaction_reaches_the_same_limit() -> Result<(), MemoryError> {
    let (mut heap, handle) = filled(64, 12)?;
    for key in 0..9 {
        assert!(dictionary_remove(&mut heap, handle, key)?.is_some());
    }
    for key in 12..21 {
        insert(&mut heap, handle, key)?;
    }
    assert_eq!(collection_length(&heap, handle)?, 12);
    assert_eq!(keys(&heap, handle)?, (9..21).collect::<Vec<_>>());
    assert_eq!(
        insert(&mut heap, handle, 21),
        Err(MemoryError::CollectionLimit)
    );
    Ok(())
}

#[test]
fn rotating_at_the_ceiling_keeps_every_survivor() -> Result<(), MemoryError> {
    let (mut heap, handle) = filled(64, 12)?;
    for key in 0..40 {
        assert!(dictionary_remove(&mut heap, handle, key)?.is_some());
        insert(&mut heap, handle, key + 12)?;
    }
    assert_eq!(keys(&heap, handle)?, (40..52).collect::<Vec<_>>());
    Ok(())
}
