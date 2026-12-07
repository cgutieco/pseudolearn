use pseudolearn_runtime::{self as runtime, Handle, ValueKind};
use pseudolearn_vm::Machine;
use std::collections::{BTreeMap, VecDeque};

pub(crate) fn published_objects(machine: &Machine<'_>) -> BTreeMap<u64, Handle> {
    let mut published = Published::default();
    published.discover(machine, crate::state_roots::published_roots(machine));
    while let Some(handle) = published.pending.pop_front() {
        published.discover(machine, outgoing_references(machine, handle));
    }
    published.handles
}

pub(crate) fn published_handle(machine: &Machine<'_>, ordinal: u64) -> Option<Handle> {
    let mut published = Published::default();
    published.discover(machine, crate::state_roots::published_roots(machine));
    loop {
        if let Some(handle) = published.handles.get(&ordinal) {
            return Some(*handle);
        }
        let next = published.pending.pop_front()?;
        published.discover(machine, outgoing_references(machine, next));
    }
}

#[derive(Default)]
struct Published {
    handles: BTreeMap<u64, Handle>,
    pending: VecDeque<Handle>,
}

impl Published {
    fn discover(&mut self, machine: &Machine<'_>, references: Vec<Handle>) {
        for handle in references {
            let Some(ordinal) = publishable_ordinal(machine, handle) else {
                continue;
            };
            if self.handles.insert(ordinal, handle).is_none() {
                self.pending.push_back(handle);
            }
        }
    }
}

fn publishable_ordinal(machine: &Machine<'_>, handle: Handle) -> Option<u64> {
    let heap = machine.heap();
    if handle.0 == 0 || runtime::text_content(heap, handle).is_ok() {
        return None;
    }
    let publishable = runtime::is_collection_allocation(heap, handle)
        || runtime::is_object_allocation(heap, handle)
        || runtime::is_array_allocation(heap, handle);
    publishable
        .then(|| runtime::allocation_ordinal(heap, handle).ok())
        .flatten()
}

fn outgoing_references(machine: &Machine<'_>, handle: Handle) -> Vec<Handle> {
    let heap = machine.heap();
    let words = if runtime::is_collection_allocation(heap, handle) {
        crate::collection_state::reference_words(machine, handle)
    } else if runtime::is_object_allocation(heap, handle) {
        field_reference_words(machine, handle)
    } else {
        cell_reference_words(machine, handle)
    };
    words
        .into_iter()
        .filter_map(|word| u32::try_from(word).ok())
        .map(Handle)
        .collect()
}

fn field_reference_words(machine: &Machine<'_>, handle: Handle) -> Vec<u64> {
    let heap = machine.heap();
    let Some(field_count) = runtime::object_class_identifier(heap, handle)
        .ok()
        .and_then(|identifier| pseudolearn_vm::machine_program(machine).class_schema(identifier))
        .map(|schema| schema.fields.len())
    else {
        return Vec::new();
    };
    let kinds = runtime::object_field_kinds(heap, handle).unwrap_or_default();
    kinds
        .into_iter()
        .take(field_count)
        .enumerate()
        .filter(|(index, kind)| {
            *kind == ValueKind::Reference
                && runtime::is_defined_field(heap, handle, *index).unwrap_or(false)
        })
        .filter_map(|(index, _)| runtime::read_field_raw(heap, handle, index).ok())
        .collect()
}

fn cell_reference_words(machine: &Machine<'_>, handle: Handle) -> Vec<u64> {
    let heap = machine.heap();
    if runtime::array_element_kind(heap, handle) != Ok(ValueKind::Reference) {
        return Vec::new();
    }
    let total = runtime::array_dimensions(heap, handle)
        .ok()
        .and_then(|dimensions| {
            dimensions.iter().try_fold(1_usize, |total, dimension| {
                total.checked_mul(usize::try_from(*dimension).ok()?)
            })
        })
        .unwrap_or(0);
    (0..total)
        .filter(|index| runtime::is_defined_element(heap, handle, *index).unwrap_or(false))
        .filter_map(|index| runtime::read_element_raw(heap, handle, index).ok())
        .collect()
}
