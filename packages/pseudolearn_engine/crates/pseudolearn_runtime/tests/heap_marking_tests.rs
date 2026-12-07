use pseudolearn_abi::{DictionaryKeyKind, DictionaryLayout, VectorLayout};
use pseudolearn_runtime::{
    CollectionWords, Handle, Heap, MemoryError, MemoryOptions, ObjectLayout, ValueKind,
    dictionary_remove, dictionary_set, heap_live_cells, live_allocation_handles, new_array,
    new_dictionary, new_object, new_text, write_element, write_field,
};

fn pair_layout() -> ObjectLayout {
    ObjectLayout {
        class: 0,
        fields: vec![ValueKind::Reference, ValueKind::Reference],
        dense: false,
        references: vec![0, 1],
    }
}

fn reference_dictionary() -> DictionaryLayout {
    DictionaryLayout {
        key: DictionaryKeyKind::Integer,
        value: VectorLayout {
            scalar_words: 0,
            reference_words: 1,
            type_identity: 0,
        },
    }
}

fn link(heap: &mut Heap, source: Handle, target: (usize, Handle)) -> Result<(), MemoryError> {
    write_field(heap, source, (target.0, u64::from(target.1.0)))
}

fn assert_marking_matches_collection(
    heap: &mut Heap,
    roots: &[Handle],
    survivors: &[Handle],
    released: &[Handle],
) -> Result<u64, MemoryError> {
    let reachable = heap.reachable_cells(roots)?;
    heap.collect(roots)?;
    assert_eq!(heap_live_cells(heap), reachable);
    assert_eq!(heap.reachable_cells(roots)?, reachable);
    let live = live_allocation_handles(heap);
    for handle in survivors {
        assert!(live.contains(handle));
    }
    for handle in released {
        assert!(!live.contains(handle));
    }
    Ok(reachable)
}

#[test]
fn cyclic_objects_are_counted_once_by_marking_and_collection() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let first = new_object(&mut heap, pair_layout(), &[])?;
    let second = new_object(&mut heap, pair_layout(), &[first])?;
    let third = new_object(&mut heap, pair_layout(), &[first, second])?;
    let detached = new_object(&mut heap, pair_layout(), &[first, second, third])?;
    link(&mut heap, first, (0, second))?;
    link(&mut heap, second, (0, third))?;
    link(&mut heap, third, (0, first))?;
    link(&mut heap, third, (1, third))?;
    link(&mut heap, detached, (0, first))?;
    let reachable = assert_marking_matches_collection(
        &mut heap,
        &[second],
        &[first, second, third],
        &[detached],
    )?;
    assert_eq!(reachable, 9);
    Ok(())
}

#[test]
fn a_self_referencing_object_survives_as_a_single_block() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let lonely = new_object(&mut heap, pair_layout(), &[])?;
    link(&mut heap, lonely, (0, lonely))?;
    link(&mut heap, lonely, (1, lonely))?;
    let reachable =
        assert_marking_matches_collection(&mut heap, &[lonely, lonely], &[lonely], &[])?;
    assert_eq!(reachable, 3);
    Ok(())
}

#[test]
fn arrays_of_references_mark_their_present_elements() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let array = new_array(&mut heap, ValueKind::Reference, &[3], &[])?;
    let text = new_text(&mut heap, "crab", false, &[array])?;
    let object = new_object(&mut heap, pair_layout(), &[array, text])?;
    let orphan = new_text(&mut heap, "lost", false, &[array, text, object])?;
    write_element(&mut heap, array, (&[0], u64::from(text.0)))?;
    write_element(&mut heap, array, (&[2], u64::from(object.0)))?;
    link(&mut heap, object, (1, array))?;
    let reachable =
        assert_marking_matches_collection(&mut heap, &[array], &[array, text, object], &[orphan])?;
    assert_eq!(reachable, 4 + 2 + 3);
    Ok(())
}

#[test]
fn an_empty_reference_array_marks_only_itself() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let array = new_array(&mut heap, ValueKind::Reference, &[0], &[])?;
    let orphan = new_text(&mut heap, "x", false, &[array])?;
    let reachable = assert_marking_matches_collection(&mut heap, &[array], &[array], &[orphan])?;
    assert_eq!(reachable, 1);
    Ok(())
}

#[test]
fn dictionaries_mark_reference_values_and_skip_removed_holes() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let dictionary = new_dictionary(&mut heap, reference_dictionary(), &[])?;
    let mut values = Vec::new();
    for key in 0..4_u64 {
        let mut roots = vec![dictionary];
        roots.extend_from_slice(&values);
        let value = new_object(&mut heap, pair_layout(), &roots)?;
        values.push(value);
        let words = CollectionWords {
            scalars: Vec::new(),
            references: vec![value],
        };
        roots.push(value);
        dictionary_set(&mut heap, dictionary, (key, words), &roots)?;
    }
    let removed = values.get(1).copied().ok_or(MemoryError::Internal)?;
    let kept = values.get(2).copied().ok_or(MemoryError::Internal)?;
    link(&mut heap, kept, (0, dictionary))?;
    assert!(dictionary_remove(&mut heap, dictionary, 1)?.is_some());
    let survivors: Vec<Handle> = values
        .iter()
        .copied()
        .filter(|value| *value != removed)
        .collect();
    assert_marking_matches_collection(&mut heap, &[kept], &survivors, &[removed])?;
    assert!(live_allocation_handles(&heap).contains(&dictionary));
    Ok(())
}

#[test]
fn marking_through_a_dictionary_equals_the_sum_of_its_reachable_parts() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let dictionary = new_dictionary(&mut heap, reference_dictionary(), &[])?;
    let empty = heap.reachable_cells(&[dictionary])?;
    let value = new_text(&mut heap, "valor", false, &[dictionary])?;
    let words = CollectionWords {
        scalars: Vec::new(),
        references: vec![value],
    };
    dictionary_set(&mut heap, dictionary, (7, words), &[dictionary, value])?;
    let filled = heap.reachable_cells(&[dictionary])?;
    assert!(filled >= empty.saturating_add(2));
    assert_eq!(
        heap.reachable_cells(&[dictionary, value])?,
        filled,
        "a value reached twice is counted once"
    );
    assert_marking_matches_collection(&mut heap, &[dictionary], &[dictionary, value], &[])?;
    Ok(())
}

#[test]
fn an_absent_root_is_ignored_by_marking_and_collection() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let object = new_object(&mut heap, pair_layout(), &[])?;
    let orphan = new_object(&mut heap, pair_layout(), &[object])?;
    assert_eq!(heap.reachable_cells(&[Handle(0)])?, 0);
    assert_eq!(heap.reachable_cells(&[])?, 0);
    let reachable = assert_marking_matches_collection(
        &mut heap,
        &[Handle(0), object, Handle(0)],
        &[object],
        &[orphan],
    )?;
    assert_eq!(reachable, 3);
    Ok(())
}

#[test]
fn a_released_root_is_rejected_without_altering_the_heap() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let kept = new_object(&mut heap, pair_layout(), &[])?;
    let released = new_object(&mut heap, pair_layout(), &[kept])?;
    heap.collect(&[kept])?;
    let before = heap.clone();
    assert_eq!(
        heap.reachable_cells(&[kept, released]),
        Err(MemoryError::Internal)
    );
    assert_eq!(heap.collect(&[kept, released]), Err(MemoryError::Internal));
    assert_eq!(heap, before);
    Ok(())
}

#[test]
fn a_root_outside_the_heap_is_rejected() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let kept = new_array(&mut heap, ValueKind::Integer, &[2], &[])?;
    let outside = Handle(u32::MAX);
    assert_eq!(heap.reachable_cells(&[outside]), Err(MemoryError::Internal));
    assert_eq!(heap.collect(&[kept, outside]), Err(MemoryError::Internal));
    assert!(live_allocation_handles(&heap).contains(&kept));
    Ok(())
}

#[test]
fn a_root_pointing_inside_a_block_is_rejected() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let array = new_array(&mut heap, ValueKind::Integer, &[4], &[])?;
    let interior = Handle(array.0.checked_add(1).ok_or(MemoryError::Internal)?);
    assert_eq!(
        heap.reachable_cells(&[interior]),
        Err(MemoryError::Internal)
    );
    assert_eq!(heap.collect(&[interior]), Err(MemoryError::Internal));
    assert!(live_allocation_handles(&heap).contains(&array));
    Ok(())
}
