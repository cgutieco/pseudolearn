use crate::execution_resource::ExecutionResource;
use crate::{ApiDiagnostic, ApiError, ExecuteRequest};
use serde_json::Value;

#[cfg(test)]
#[path = "console_execution_tests.rs"]
mod console_execution_tests;

#[derive(Clone, Debug, PartialEq)]
pub enum ConsoleTermination {
    Running,
    AwaitingEffects(Vec<Value>),
    AwaitingInput,
    Ended { completed: bool, exit_code: u8 },
}

#[derive(Debug, PartialEq)]
pub struct ConsoleStep<'execution> {
    pub output: &'execution str,
    pub error_ranges: &'execution [(usize, usize)],
    pub termination: ConsoleTermination,
}

pub struct ConsoleExecution {
    execution: ExecutionResource,
}

impl ConsoleExecution {
    pub fn start(request: &ExecuteRequest) -> Result<Self, ApiError> {
        let execution = ExecutionResource::start_console(request)?;
        Ok(Self { execution })
    }

    pub fn advance(&mut self, batch_size: usize) -> Result<ConsoleStep<'_>, ApiError> {
        self.execution.advance_console(batch_size)?;
        Ok(self.execution.console_step())
    }

    pub fn deliver_effect(&mut self, effect_sequence: u64, reply: Value) -> Result<(), ApiError> {
        self.execution
            .deliver_console_effect(effect_sequence, reply)
    }

    pub fn supply_input(&mut self, text: &str) -> Result<(), ApiError> {
        self.execution.supply_console_input(text)
    }

    pub fn diagnostics(&self) -> Vec<ApiDiagnostic> {
        self.execution.console_diagnostics()
    }

    pub fn tape_bytes(&self) -> Result<Vec<u8>, ApiError> {
        self.execution.console_tape_bytes()
    }
}
