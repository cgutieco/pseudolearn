use super::{ControlFrame, Machine, TaskContext, cells::Cell, tasks::VmTasks};
use crate::load::LoadedFunction;
use crate::{Fault, evaluate::INVALID_BYTECODE};
use pseudolearn_runtime::{Handle, ValueKind};

pub(super) struct RootState<'banks, 'output> {
    pub(super) references: &'banks [u32],
    pub(super) cells: &'banks [Cell],
    pub(super) probed: bool,
    pub(super) roots: &'output mut Vec<Handle>,
}

impl Machine<'_> {
    pub(super) fn memory_roots(&mut self) -> Result<Vec<Handle>, Fault> {
        self.root_collections
            .set(self.root_collections.get().saturating_add(1));
        let mut roots = Vec::new();
        let mut state = RootState {
            references: &self.references,
            cells: &self.cells,
            probed: self.probed,
            roots: &mut roots,
        };
        collect_frame_roots(
            self.current.as_ref(),
            (
                self.cursor.program_counter.saturating_sub(1),
                self.cursor.reference_base,
            ),
            &mut state,
        )?;
        collect_suspended_roots(&self.frames, &self.tasks, &mut state)?;
        roots.extend(self.tasks.value_roots());
        if self.options.inspect_memory {
            let cells = self
                .heap
                .reachable_cells(&roots)
                .map_err(super::memory::memory_fault)?;
            self.memory_counts.push(crate::MemoryCount {
                function: self.current.name.clone(),
                program_counter: self.cursor.program_counter.saturating_sub(1),
                cells,
            });
        }
        Ok(roots)
    }
}

pub(super) fn collect_suspended_roots(
    frames: &[ControlFrame],
    tasks: &VmTasks,
    state: &mut RootState<'_, '_>,
) -> Result<(), Fault> {
    for frame in frames {
        let mut continuation = *frame
            .function
            .continuations
            .get(frame.return_point)
            .ok_or(INVALID_BYTECODE)?;
        if state.probed {
            continuation = *frame
                .function
                .fast_to_probed_returns
                .get(continuation)
                .ok_or(INVALID_BYTECODE)?;
        }
        collect_frame_roots(
            frame.function.as_ref(),
            (continuation.saturating_sub(1), frame.reference_base),
            state,
        )?;
    }
    for context in tasks.contexts() {
        append_context_roots(context, state)?;
    }
    Ok(())
}

pub(super) fn collect_frame_roots(
    function: &LoadedFunction,
    (position, base): (usize, usize),
    state: &mut RootState<'_, '_>,
) -> Result<(), Fault> {
    let maps = if state.probed {
        &function.probed_roots
    } else {
        &function.roots
    };
    let slots = maps.get(position).ok_or(INVALID_BYTECODE)?;
    for (register, is_cell) in slots {
        let absolute = base
            .checked_add(usize::from(*register))
            .ok_or(INVALID_BYTECODE)?;
        let bits = *state.references.get(absolute).ok_or(INVALID_BYTECODE)?;
        if bits == 0 {
            continue;
        }
        if *is_cell {
            append_cell_roots(bits, state)?;
        } else {
            state.roots.push(Handle(bits));
        }
    }
    Ok(())
}

fn append_context_roots(context: &TaskContext, state: &mut RootState<'_, '_>) -> Result<(), Fault> {
    state
        .roots
        .extend(context.spills.iter().map(|frame| frame.handle));
    Ok(())
}

fn append_cell_roots(bits: u32, state: &mut RootState<'_, '_>) -> Result<(), Fault> {
    let index = usize::try_from(bits.checked_sub(1).ok_or(INVALID_BYTECODE)?)
        .map_err(|_| INVALID_BYTECODE)?;
    match state.cells.get(index).ok_or(INVALID_BYTECODE)? {
        Cell::Managed(cell) => state.roots.push(cell.owner),
        Cell::Local {
            kind: ValueKind::Reference,
            absolute,
            ..
        } => {
            state.roots.push(Handle(
                *state.references.get(*absolute).ok_or(INVALID_BYTECODE)?,
            ));
        }
        _ => {}
    }
    Ok(())
}
