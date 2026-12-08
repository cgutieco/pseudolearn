use crate::error::CliError;
use serde_json::Value;

#[cfg(test)]
#[path = "tape_window_tests.rs"]
mod tape_window_tests;

pub(crate) struct TapeWindow {
    entries: Vec<Value>,
}

impl TapeWindow {
    pub(crate) fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub(crate) fn request_start(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn absorb(&mut self, response: &mut Value) -> Result<(), CliError> {
        let from = match response.get("effect_tape_from").and_then(Value::as_u64) {
            Some(start) => usize::try_from(start)
                .map_err(|_| CliError::Operational("invalid tape window start".to_owned()))?,
            None => 0,
        };
        let Some(tape) = response
            .get_mut("effect_tape")
            .and_then(Value::as_object_mut)
        else {
            return Ok(());
        };
        self.entries.truncate(from);
        if let Some(entries) = tape.get_mut("entries").and_then(Value::as_array_mut) {
            for entry in entries.iter_mut() {
                self.entries.push(entry.take());
            }
        }
        Ok(())
    }

    pub(crate) fn splice(&mut self, response: &mut Value) {
        let Some(fields) = response.as_object_mut() else {
            return;
        };
        fields.remove("effect_tape_from");
        let Some(tape) = fields.get_mut("effect_tape").and_then(Value::as_object_mut) else {
            return;
        };
        if let Some(slot) = tape.get_mut("entries") {
            *slot = Value::Array(std::mem::take(&mut self.entries));
        }
    }
}
