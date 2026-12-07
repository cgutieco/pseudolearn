use pseudolearn_runtime::{
    CollectionPolicy, Handle, Heap, MemoryError, MemoryOptions, ObjectLayout, ValueKind,
    heap_allocated_cells, heap_live_cells, new_array, new_object, new_text, object_layout_cells,
    text_cells,
};

#[derive(Clone, Copy)]
enum Allocation {
    Array(i64),
    Text(&'static str),
    Object,
}

fn object_layout() -> ObjectLayout {
    ObjectLayout {
        class: 0,
        fields: vec![ValueKind::Integer, ValueKind::Reference, ValueKind::Real],
        dense: false,
        references: vec![1],
    }
}

fn heap_with(cells: u64, collection_minimum: u64, collection: CollectionPolicy) -> Heap {
    Heap::new(MemoryOptions {
        cells,
        collection,
        collection_minimum,
    })
}

fn allocation_cells(allocation: Allocation) -> Result<u64, MemoryError> {
    match allocation {
        Allocation::Array(length) => u64::try_from(length)
            .map_err(|_| MemoryError::Internal)?
            .checked_add(1)
            .ok_or(MemoryError::Internal),
        Allocation::Text(text) => {
            text_cells(u64::try_from(text.chars().count()).map_err(|_| MemoryError::Internal)?)
        }
        Allocation::Object => Ok(object_layout_cells(&object_layout())),
    }
}

fn perform(
    heap: &mut Heap,
    allocation: Allocation,
    roots: &[Handle],
) -> Result<Handle, MemoryError> {
    match allocation {
        Allocation::Array(length) => new_array(heap, ValueKind::Integer, &[length], roots),
        Allocation::Text(text) => new_text(heap, text, false, roots),
        Allocation::Object => new_object(heap, object_layout(), roots),
    }
}

fn sequence() -> Vec<Allocation> {
    let pattern = [
        Allocation::Array(3),
        Allocation::Text("hola"),
        Allocation::Object,
        Allocation::Text("ñandú y 🦀 corren juntos"),
        Allocation::Array(0),
        Allocation::Array(7),
        Allocation::Object,
        Allocation::Text(""),
    ];
    pattern.iter().copied().cycle().take(48).collect()
}

fn allocate_checked(
    heap: &mut Heap,
    allocation: Allocation,
    roots: &mut Vec<Handle>,
) -> Result<bool, MemoryError> {
    let cells = allocation_cells(allocation)?;
    let may_collect = heap.may_collect_within(cells);
    let needed = heap.needs_collection(cells);
    assert!(may_collect || !needed);
    let allocated_before = heap_allocated_cells(heap);
    let handle = perform(heap, allocation, roots)?;
    let collected = heap_allocated_cells(heap) != allocated_before.saturating_add(cells);
    assert!(may_collect || !collected);
    assert_eq!(collected, needed);
    if roots.len() >= 4 {
        roots.remove(0);
    }
    roots.push(handle);
    Ok(needed)
}

#[test]
fn every_needed_collection_is_announced_before_a_single_allocation() -> Result<(), MemoryError> {
    let mut heap = heap_with(96, 24, CollectionPolicy::Automatic);
    let mut roots = Vec::new();
    let mut collections = 0_u32;
    for allocation in sequence() {
        if allocate_checked(&mut heap, allocation, &mut roots)? {
            collections = collections.saturating_add(1);
        }
    }
    assert!(collections > 0);
    Ok(())
}

#[test]
fn a_group_bound_announces_any_collection_inside_the_group() -> Result<(), MemoryError> {
    let mut heap = heap_with(80, 16, CollectionPolicy::Automatic);
    let mut roots = Vec::new();
    let mut announced_groups = 0_u32;
    for group in sequence().chunks(3) {
        let total = group.iter().try_fold(0_u64, |total, allocation| {
            total
                .checked_add(allocation_cells(*allocation)?)
                .ok_or(MemoryError::Internal)
        })?;
        let group_may_collect = heap.may_collect_within(total);
        let mut any_needed = false;
        for allocation in group {
            any_needed |= allocate_checked(&mut heap, *allocation, &mut roots)?;
        }
        assert!(group_may_collect || !any_needed);
        if group_may_collect {
            announced_groups = announced_groups.saturating_add(1);
        }
    }
    assert!(announced_groups > 0);
    Ok(())
}

#[test]
fn a_quiet_group_bound_lets_the_group_allocate_without_collecting() -> Result<(), MemoryError> {
    let mut heap = heap_with(1 << 12, 1 << 10, CollectionPolicy::Automatic);
    assert!(!heap.may_collect_within(12));
    let mut roots = Vec::new();
    for allocation in [
        Allocation::Array(3),
        Allocation::Object,
        Allocation::Text("hola"),
    ] {
        assert!(!allocate_checked(&mut heap, allocation, &mut roots)?);
    }
    assert_eq!(heap_allocated_cells(&heap), 4 + 4 + 2);
    Ok(())
}

#[test]
fn forced_policy_always_may_collect() {
    let heap = heap_with(1 << 12, 1 << 10, CollectionPolicy::Forced);
    for cells in [0, 1, 64, u64::MAX] {
        assert!(heap.may_collect_within(cells));
        assert!(heap.needs_collection(cells));
    }
}

#[test]
fn reaching_the_budget_exactly_does_not_announce_a_collection() -> Result<(), MemoryError> {
    let mut heap = heap_with(20, 1 << 10, CollectionPolicy::Automatic);
    assert!(!heap.may_collect_within(20));
    assert!(heap.may_collect_within(21));
    let kept = new_array(&mut heap, ValueKind::Integer, &[4], &[])?;
    heap.collect(&[kept])?;
    assert_eq!(heap_live_cells(&heap), 5);
    assert_eq!(heap_allocated_cells(&heap), 0);
    assert!(!heap.may_collect_within(15));
    assert!(!heap.needs_collection(15));
    assert!(heap.may_collect_within(16));
    assert!(heap.needs_collection(16));
    assert!(heap.may_collect_within(u64::MAX));
    Ok(())
}

#[test]
fn reaching_the_budget_exactly_with_a_low_threshold_still_announces() {
    let heap = heap_with(20, 20, CollectionPolicy::Automatic);
    assert!(heap.may_collect_within(20));
    assert!(!heap.needs_collection(20));
    assert!(!heap.may_collect_within(19));
}

#[test]
fn the_threshold_reached_by_the_first_allocation_announces_the_second() -> Result<(), MemoryError> {
    let mut heap = heap_with(1 << 12, 10, CollectionPolicy::Automatic);
    let group = [Allocation::Array(9), Allocation::Array(0)];
    assert!(heap.may_collect_within(11));
    assert!(heap.may_collect_within(10));
    assert!(!heap.may_collect_within(9));
    let mut roots = Vec::new();
    let [first, second] = group;
    assert!(!allocate_checked(&mut heap, first, &mut roots)?);
    assert_eq!(heap_allocated_cells(&heap), 10);
    assert!(heap.needs_collection(1));
    assert!(heap.may_collect_within(0));
    assert!(allocate_checked(&mut heap, second, &mut roots)?);
    assert_eq!(heap_live_cells(&heap), 10);
    assert_eq!(heap_allocated_cells(&heap), 1);
    Ok(())
}

#[test]
fn disabled_policy_announces_only_when_the_budget_or_threshold_is_crossed() {
    let heap = heap_with(8, 1 << 10, CollectionPolicy::Disabled);
    assert!(!heap.may_collect_within(0));
    assert!(!heap.may_collect_within(8));
    assert!(heap.may_collect_within(9));
}
