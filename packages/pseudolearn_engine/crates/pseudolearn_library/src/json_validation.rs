#![forbid(unsafe_code)]

use crate::json_syntax_error::{JsonSyntaxCode, JsonSyntaxError};
use crate::json_validation_scalars::{scan_literal, scan_number};
use crate::json_validation_strings::scan_string;
use std::collections::BTreeSet;

enum OpenContainer {
    Array,
    Object(BTreeSet<String>),
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Expect {
    Value,
    ValueOrArrayClose,
    KeyOrObjectClose,
    Key,
    Colon,
    SeparatorOrClose,
    Finished,
}

struct Validation<'text> {
    text: &'text str,
    cursor: usize,
    open: Vec<OpenContainer>,
    maximum_depth: usize,
}

pub(crate) fn validate(text: &str, maximum_depth: usize) -> Result<(), JsonSyntaxError> {
    let mut validation = Validation {
        text,
        cursor: 0,
        open: Vec::new(),
        maximum_depth,
    };
    let mut expect = Expect::Value;
    loop {
        validation.skip_whitespace();
        let Some(byte) = validation.peek() else {
            return validation.at_end(expect);
        };
        expect = match expect {
            Expect::Value => validation.value(byte)?,
            Expect::ValueOrArrayClose if byte == b']' => validation.close(),
            Expect::ValueOrArrayClose => validation.value(byte)?,
            Expect::KeyOrObjectClose if byte == b'}' => validation.close(),
            Expect::KeyOrObjectClose | Expect::Key => validation.key(byte)?,
            Expect::Colon => validation.colon(byte)?,
            Expect::SeparatorOrClose => validation.separator_or_close(byte)?,
            Expect::Finished => return Err(validation.unexpected(JsonSyntaxCode::TrailingContent)),
        };
    }
}

impl Validation<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.cursor).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.cursor = self.cursor.saturating_add(1);
        }
    }

    fn at_end(&self, expect: Expect) -> Result<(), JsonSyntaxError> {
        if expect == Expect::Finished {
            return Ok(());
        }
        Err(JsonSyntaxError::unexpected_end(self.text))
    }

    fn unexpected(&self, code: JsonSyntaxCode) -> JsonSyntaxError {
        JsonSyntaxError::after_byte(code, self.cursor)
    }

    fn value(&mut self, byte: u8) -> Result<Expect, JsonSyntaxError> {
        match byte {
            b'[' => self.open_container(OpenContainer::Array, Expect::ValueOrArrayClose),
            b'{' => self.open_container(
                OpenContainer::Object(BTreeSet::new()),
                Expect::KeyOrObjectClose,
            ),
            b'"' => {
                self.cursor = scan_string(self.text, self.cursor)?.1;
                Ok(self.after_value())
            }
            b'-' | b'0'..=b'9' => {
                self.cursor = scan_number(self.text, self.cursor)?;
                Ok(self.after_value())
            }
            b't' | b'f' | b'n' => {
                self.cursor = scan_literal(self.text, self.cursor)?;
                Ok(self.after_value())
            }
            _ => Err(self.unexpected(JsonSyntaxCode::InvalidSyntax)),
        }
    }

    fn open_container(
        &mut self,
        container: OpenContainer,
        next: Expect,
    ) -> Result<Expect, JsonSyntaxError> {
        self.cursor = self.cursor.saturating_add(1);
        if self.open.len() >= self.maximum_depth {
            let in_array = matches!(container, OpenContainer::Array);
            return Err(self.abandon(JsonSyntaxCode::DepthExceeded, in_array));
        }
        self.open.push(container);
        Ok(next)
    }

    fn key(&mut self, byte: u8) -> Result<Expect, JsonSyntaxError> {
        if byte != b'"' {
            return Err(self.unexpected(JsonSyntaxCode::InvalidSyntax));
        }
        let (name, end) = scan_string(self.text, self.cursor)?;
        self.cursor = end;
        let fresh = match self.open.last_mut() {
            Some(OpenContainer::Object(names)) => names.insert(name),
            _ => true,
        };
        if !fresh {
            return Err(self.abandon(JsonSyntaxCode::DuplicateKey, false));
        }
        Ok(Expect::Colon)
    }

    fn abandon(&mut self, code: JsonSyntaxCode, in_array: bool) -> JsonSyntaxError {
        self.skip_whitespace();
        match (self.peek(), in_array) {
            (Some(b']'), true) | (Some(b'}'), false) => self.cursor = self.cursor.saturating_add(1),
            (Some(b','), true) => {
                self.cursor = self.cursor.saturating_add(1);
                self.skip_whitespace();
            }
            _ => {}
        }
        JsonSyntaxError::consumed(code, self.cursor)
    }

    fn colon(&mut self, byte: u8) -> Result<Expect, JsonSyntaxError> {
        if byte != b':' {
            return Err(self.unexpected(JsonSyntaxCode::InvalidSyntax));
        }
        self.cursor = self.cursor.saturating_add(1);
        Ok(Expect::Value)
    }

    fn separator_or_close(&mut self, byte: u8) -> Result<Expect, JsonSyntaxError> {
        let in_array = matches!(self.open.last(), Some(OpenContainer::Array));
        match (byte, in_array) {
            (b',', true) => self.consume(Expect::Value),
            (b',', false) => self.consume(Expect::Key),
            (b']', true) | (b'}', false) => Ok(self.close()),
            _ => Err(self.unexpected(JsonSyntaxCode::InvalidSyntax)),
        }
    }

    fn consume(&mut self, next: Expect) -> Result<Expect, JsonSyntaxError> {
        self.cursor = self.cursor.saturating_add(1);
        Ok(next)
    }

    fn close(&mut self) -> Expect {
        self.cursor = self.cursor.saturating_add(1);
        self.open.pop();
        self.after_value()
    }

    fn after_value(&self) -> Expect {
        if self.open.is_empty() {
            Expect::Finished
        } else {
            Expect::SeparatorOrClose
        }
    }
}
