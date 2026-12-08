#![forbid(unsafe_code)]

use crate::Fault;
use crate::evaluate::integer_of;
use crate::events::{EventPayload, TraceClass, TraceEvent};
use crate::machine::{Flow, Machine};

impl Machine<'_> {
    pub(crate) fn write_integer(&mut self, word: u64, newline: bool) -> Result<Flow, Fault> {
        let mut text = integer_of(word).to_string();
        if newline {
            text.push('\n');
        }
        if !self.output_suppressed {
            self.emit_output(&text);
            self.output.push_str(&text);
            self.boundary.hit = true;
        }
        Ok(Flow::Continue)
    }

    pub(crate) fn write_integer_register(
        &mut self,
        source: u16,
        newline: bool,
    ) -> Result<Flow, Fault> {
        let word = self.scalar(source)?;
        self.write_integer(word, newline)
    }

    pub(crate) fn emit_output(&mut self, text: &str) {
        if self.probed {
            let line = self.current_line();
            let depth = self.current_depth();
            self.push_event(TraceEvent {
                class: TraceClass::Output,
                line,
                depth,
                span: self.current_span(),
                payload: Some(EventPayload::Output {
                    texto: text.to_owned(),
                }),
            });
        }
    }
}
