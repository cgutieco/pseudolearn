use crate::{
    CollectionWords, Heap, MemoryOptions, collection_load_word, new_vector, snapshot_copy,
};
use pseudolearn_abi::VectorLayout;

fn layout(references: u32) -> VectorLayout {
    VectorLayout {
        scalar_words: u32::from(references == 0),
        reference_words: references,
        type_identity: 1,
    }
}

#[test]
fn copies_nested_aliases_independently_of_the_original() -> Result<(), crate::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let child = new_vector(&mut heap, layout(0), &[])?;
    vector_append(
        &mut heap,
        child,
        &CollectionWords {
            scalars: vec![7],
            references: vec![],
        },
        &[],
    )?;
    let parent = new_vector(&mut heap, layout(1), &[child])?;
    for _ in 0..2 {
        vector_append(
            &mut heap,
            parent,
            &CollectionWords {
                scalars: vec![],
                references: vec![child],
            },
            &[parent, child],
        )?;
    }
    let copied = snapshot_copy(&mut heap, parent, &[parent])?;
    let first = collection_load_word(&heap, copied, (0, 0))?;
    let second = collection_load_word(&heap, copied, (1, 0))?;
    assert_eq!(first, second);
    assert_ne!(first, u64::from(child.0));
    crate::vector_set(
        &mut heap,
        child,
        (
            0,
            CollectionWords {
                scalars: vec![9],
                references: vec![],
            },
        ),
    )?;
    let first = crate::Handle(u32::try_from(first).map_err(|_| crate::MemoryError::Internal)?);
    assert_eq!(collection_load_word(&heap, first, (0, 0))?, 7);
    Ok(())
}

#[test]
fn preserves_cycles_without_recursion() -> Result<(), crate::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let original = new_vector(&mut heap, layout(1), &[])?;
    vector_append(
        &mut heap,
        original,
        &CollectionWords {
            scalars: vec![],
            references: vec![original],
        },
        &[original],
    )?;
    let copied = snapshot_copy(&mut heap, original, &[original])?;
    assert_ne!(copied, original);
    assert_eq!(
        collection_load_word(&heap, copied, (0, 0))?,
        u64::from(copied.0)
    );
    Ok(())
}

#[test]
fn copies_empty_vectors_and_rejects_an_exceeded_cell_budget() -> Result<(), crate::MemoryError> {
    let mut heap = Heap::new(MemoryOptions {
        cells: 2,
        ..MemoryOptions::default()
    });
    let original = new_vector(&mut heap, layout(0), &[])?;
    let copied = snapshot_copy(&mut heap, original, &[original])?;
    assert_eq!(crate::collection_length(&heap, copied)?, 0);
    assert_eq!(
        snapshot_copy(&mut heap, original, &[original, copied]),
        Err(crate::MemoryError::CellLimit)
    );
    Ok(())
}

fn vector_append(
    heap: &mut Heap,
    handle: crate::Handle,
    value: &CollectionWords,
    roots: &[crate::Handle],
) -> Result<(), crate::MemoryError> {
    let index = i64::from(crate::collection_length(heap, handle)?);
    crate::vector_insert(heap, handle, (index, value.clone()), roots)
}

#[test]
fn array_copies_preserve_independent_definition_masks() -> Result<(), crate::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let original = crate::new_array(&mut heap, crate::ValueKind::Integer, &[2], &[])?;
    crate::write_element(&mut heap, original, (&[0], 7))?;
    let copied = snapshot_copy(&mut heap, original, &[original])?;
    crate::write_element(&mut heap, original, (&[1], 9))?;
    assert_eq!(crate::read_element(&heap, copied, &[0])?, 7);
    assert_eq!(
        crate::read_element(&heap, copied, &[1]),
        Err(crate::MemoryError::Uninitialized)
    );
    Ok(())
}

#[test]
fn dictionary_copies_ignore_removed_string_keys() -> Result<(), crate::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let removed = crate::new_text(&mut heap, "removed", false, &[])?;
    let kept = crate::new_text(&mut heap, "kept", false, &[removed])?;
    let dictionary = crate::new_dictionary(
        &mut heap,
        pseudolearn_abi::DictionaryLayout {
            value: layout(0),
            key: pseudolearn_abi::DictionaryKeyKind::String,
        },
        &[removed, kept],
    )?;
    insert_dictionary(&mut heap, dictionary, removed, 1)?;
    insert_dictionary(&mut heap, dictionary, kept, 2)?;
    crate::dictionary_remove(&mut heap, dictionary, u64::from(removed.0))?;
    heap.collect(&[dictionary])?;
    let copied = snapshot_copy(&mut heap, dictionary, &[dictionary])?;
    let expected = crate::dictionary_get(&heap, dictionary, u64::from(kept.0))?;
    assert_eq!(
        crate::dictionary_get(&heap, copied, u64::from(kept.0))?,
        expected
    );
    Ok(())
}

fn insert_dictionary(
    heap: &mut Heap,
    dictionary: crate::Handle,
    key: crate::Handle,
    value: u64,
) -> Result<(), crate::MemoryError> {
    crate::dictionary_set(
        heap,
        dictionary,
        (
            u64::from(key.0),
            CollectionWords {
                scalars: vec![value],
                references: Vec::new(),
            },
        ),
        &[dictionary, key],
    )
}

#[test]
fn plans_exactly_the_cells_that_the_copy_allocates() -> Result<(), crate::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let child = new_vector(&mut heap, layout(0), &[])?;
    let parent = new_vector(&mut heap, layout(1), &[child])?;
    for _ in 0..2 {
        vector_append(
            &mut heap,
            parent,
            &CollectionWords {
                scalars: vec![],
                references: vec![child],
            },
            &[parent, child],
        )?;
    }
    let plan = crate::plan_snapshot(&heap, &[parent, parent])?;
    let planned = plan.cells();
    let before = heap.allocated_cells;
    crate::snapshot_copy_planned(&mut heap, plan, &[parent])?;
    assert!(planned > 0);
    assert_eq!(heap.allocated_cells.checked_sub(before), Some(planned));
    Ok(())
}

#[test]
fn plans_no_cells_for_absent_sources_and_returns_them_unchanged() -> Result<(), crate::MemoryError>
{
    let mut heap = Heap::new(MemoryOptions::default());
    let plan = crate::plan_snapshot(&heap, &[crate::Handle(0)])?;
    assert_eq!(plan.cells(), 0);
    assert_eq!(
        crate::snapshot_copy_planned(&mut heap, plan, &[])?,
        vec![crate::Handle(0)]
    );
    Ok(())
}

#[test]
fn plans_no_cells_for_an_empty_source_list() -> Result<(), crate::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let plan = crate::plan_snapshot(&heap, &[])?;
    assert_eq!(plan.cells(), 0);
    assert_eq!(
        crate::snapshot_copy_planned(&mut heap, plan, &[])?,
        Vec::new()
    );
    Ok(())
}

#[test]
fn a_planned_copy_that_cannot_collect_needs_no_roots() -> Result<(), crate::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let kept = new_vector(&mut heap, layout(0), &[])?;
    let original = new_vector(&mut heap, layout(0), &[kept])?;
    let plan = crate::plan_snapshot(&heap, &[original])?;
    assert!(!heap.may_collect_within(plan.cells()));
    let copied = crate::snapshot_copy_planned(&mut heap, plan, &[])?;
    assert_ne!(copied, vec![original]);
    assert!(heap.block(kept).is_ok());
    Ok(())
}

#[test]
fn a_plan_beyond_the_cell_budget_reports_that_it_may_collect() -> Result<(), crate::MemoryError> {
    let mut heap = Heap::new(MemoryOptions {
        cells: 1,
        ..MemoryOptions::default()
    });
    let original = new_vector(&mut heap, layout(0), &[])?;
    let plan = crate::plan_snapshot(&heap, &[original])?;
    assert!(heap.may_collect_within(plan.cells()));
    assert_eq!(
        crate::snapshot_copy_planned(&mut heap, plan, &[original]),
        Err(crate::MemoryError::CellLimit)
    );
    Ok(())
}

fn dictionary_buffers(
    heap: &Heap,
    dictionary: crate::Handle,
) -> Result<Vec<crate::Handle>, crate::MemoryError> {
    use pseudolearn_abi::dictionary_layout::{
        DICTIONARY_HASHES_OFFSET, DICTIONARY_INDEX_OFFSET, DICTIONARY_KEYS_OFFSET,
        DICTIONARY_OCCUPIED_OFFSET,
    };
    use pseudolearn_abi::vector_layout::{COLLECTION_REFERENCES_OFFSET, COLLECTION_SCALARS_OFFSET};
    [
        COLLECTION_SCALARS_OFFSET,
        COLLECTION_REFERENCES_OFFSET,
        DICTIONARY_KEYS_OFFSET,
        DICTIONARY_HASHES_OFFSET,
        DICTIONARY_OCCUPIED_OFFSET,
        DICTIONARY_INDEX_OFFSET,
    ]
    .into_iter()
    .map(|offset| crate::collection::buffer(heap, dictionary, offset))
    .filter(|buffer| !buffer.as_ref().is_ok_and(|handle| handle.is_absent()))
    .collect()
}

#[test]
fn copied_dictionaries_own_buffers_the_original_may_release() -> Result<(), crate::MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let original = crate::new_dictionary(
        &mut heap,
        pseudolearn_abi::DictionaryLayout {
            value: layout(0),
            key: pseudolearn_abi::DictionaryKeyKind::Integer,
        },
        &[],
    )?;
    for key in 0..8 {
        insert_dictionary(&mut heap, original, crate::Handle(key), u64::from(key))?;
    }
    let copied = snapshot_copy(&mut heap, original, &[original])?;
    let owned = dictionary_buffers(&heap, copied)?;
    let released = dictionary_buffers(&heap, original)?;
    assert!(owned.iter().all(|buffer| !released.contains(buffer)));
    insert_dictionary(&mut heap, original, crate::Handle(8), 8)?;
    assert!(released.iter().all(|buffer| heap.block(*buffer).is_err()));
    for key in 9..40 {
        insert_dictionary(&mut heap, original, crate::Handle(key), u64::from(key))?;
    }
    assert!(owned.iter().all(|buffer| heap.block(*buffer).is_ok()));
    for key in 0..8 {
        assert_eq!(
            crate::dictionary_get(&heap, copied, key)?.scalars,
            vec![key]
        );
    }
    Ok(())
}
