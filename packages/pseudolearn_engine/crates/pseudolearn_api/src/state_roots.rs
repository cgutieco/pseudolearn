use pseudolearn_bytecode::{Register, RegisterClass, ValueType};
use pseudolearn_runtime::{self as runtime, Handle, MemoryCell, ValueKind};
use pseudolearn_vm::{ActiveFrameInspection, Cell, Machine, machine_cell, machine_reference};

const RECEIVER_NAME: &str = "receiver";

pub(crate) fn published_roots(machine: &Machine<'_>) -> Vec<Handle> {
    (0..machine.active_frames_count())
        .filter_map(|position| machine.active_frame(position))
        .flat_map(|frame| frame_roots(machine, &frame))
        .collect()
}

fn frame_roots(machine: &Machine<'_>, frame: &ActiveFrameInspection<'_>) -> Vec<Handle> {
    let method = frame.function_name.contains('.');
    frame
        .names
        .iter()
        .filter(|(register, _)| register.class == RegisterClass::Reference)
        .flat_map(|(register, name)| {
            register_roots(
                machine,
                frame,
                *register,
                method || name.as_str() != RECEIVER_NAME,
            )
        })
        .collect()
}

fn register_roots(
    machine: &Machine<'_>,
    frame: &ActiveFrameInspection<'_>,
    register: Register,
    visible: bool,
) -> Vec<Handle> {
    let index = usize::from(register.index);
    let Some(word) = frame
        .reference_base
        .checked_add(index)
        .and_then(|slot| machine_reference(machine, slot))
    else {
        return Vec::new();
    };
    if !matches!(frame.reference_types.get(index), Some(ValueType::Cell(_))) {
        return visible.then_some(Handle(word)).into_iter().collect();
    }
    cell_roots(machine, word)
}

fn cell_roots(machine: &Machine<'_>, word: u32) -> Vec<Handle> {
    let cell = word
        .checked_sub(1)
        .and_then(|index| usize::try_from(index).ok())
        .and_then(|index| machine_cell(machine, index));
    match cell {
        Some(Cell::Local {
            slot,
            absolute,
            kind: ValueKind::Reference,
        }) if slot.class == RegisterClass::Reference => machine_reference(machine, absolute)
            .map(Handle)
            .into_iter()
            .collect(),
        Some(Cell::Managed(cell)) => {
            let mut roots = vec![cell.owner];
            roots.extend(managed_value(machine, cell));
            roots
        }
        _ => Vec::new(),
    }
}

fn managed_value(machine: &Machine<'_>, cell: MemoryCell) -> Option<Handle> {
    let heap = machine.heap();
    let (kind, defined) = if runtime::is_array_allocation(heap, cell.owner) {
        (
            runtime::array_element_kind(heap, cell.owner).ok()?,
            runtime::is_defined_element(heap, cell.owner, cell.index).ok()?,
        )
    } else {
        (
            runtime::object_field_kind(heap, cell.owner, cell.index).ok()?,
            runtime::is_defined_field(heap, cell.owner, cell.index).ok()?,
        )
    };
    if kind != ValueKind::Reference || !defined {
        return None;
    }
    let word = runtime::read_memory_cell(heap, cell).ok()?;
    u32::try_from(word).ok().map(Handle)
}
