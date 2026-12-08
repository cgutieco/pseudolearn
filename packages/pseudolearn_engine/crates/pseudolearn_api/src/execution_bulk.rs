use super::ExecutionResource;
use crate::ApiError;
use pseudolearn_vm::machine_event_count;

impl ExecutionResource {
    pub(super) fn drive_bulk(&mut self, maximum: usize) -> Result<(), ApiError> {
        let initial_count = machine_event_count(&self.machine);
        let target = initial_count.saturating_add(maximum);
        loop {
            let exit = if self.hosts.completing_effect {
                self.machine.step_instruction()
            } else {
                self.machine.run_to_boundary(target)
            };
            self.capture_step_output()?;
            if let Some(exit) = exit {
                let again = self.handle_exit(exit)?;
                if again {
                    continue;
                }
                break;
            }
            let emitted = machine_event_count(&self.machine).saturating_sub(initial_count);
            if emitted >= maximum {
                break;
            }
        }
        Ok(())
    }
}
