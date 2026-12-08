use super::roots::{RootState, collect_frame_roots, collect_suspended_roots};
use super::{ControlFrame, Machine, cells::Cell, tasks::VmTasks};
use crate::Fault;
use crate::load::LoadedFunction;
use pseudolearn_runtime::{Handle, MemoryError, RootSource};

#[cfg(test)]
#[path = "lazy_roots_tests.rs"]
mod lazy_roots_tests;

macro_rules! lazy_roots {
    ($machine:ident) => {
        super::lazy_roots::VmRootSource {
            current: $machine.current.as_ref(),
            program_counter: $machine.cursor.program_counter,
            reference_base: $machine.cursor.reference_base,
            frames: &$machine.frames,
            references: &$machine.references,
            cells: &$machine.cells,
            tasks: &$machine.tasks,
            probed: $machine.probed,
            counter: &$machine.root_collections,
        }
    };
}

pub(super) struct VmRootSource<'machine> {
    pub(super) current: &'machine LoadedFunction,
    pub(super) program_counter: usize,
    pub(super) reference_base: usize,
    pub(super) frames: &'machine [ControlFrame],
    pub(super) references: &'machine [u32],
    pub(super) cells: &'machine [Cell],
    pub(super) tasks: &'machine VmTasks,
    pub(super) probed: bool,
    pub(super) counter: &'machine std::cell::Cell<u64>,
}

impl RootSource for VmRootSource<'_> {
    fn collect_roots(&mut self, output: &mut Vec<Handle>) -> Result<(), MemoryError> {
        self.counter.set(self.counter.get().saturating_add(1));
        let mut state = RootState {
            references: self.references,
            cells: self.cells,
            probed: self.probed,
            roots: output,
        };
        collect_frame_roots(
            self.current,
            (self.program_counter.saturating_sub(1), self.reference_base),
            &mut state,
        )
        .map_err(|_| MemoryError::Internal)?;
        collect_suspended_roots(self.frames, self.tasks, &mut state)
            .map_err(|_| MemoryError::Internal)?;
        output.extend(self.tasks.value_roots());
        Ok(())
    }
}

impl Machine<'_> {
    pub(super) fn prepare_inspect_memory(&mut self) -> Result<(), Fault> {
        if self.options.inspect_memory {
            let _ = self.memory_roots()?;
        }
        Ok(())
    }
}
