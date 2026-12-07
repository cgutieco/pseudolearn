use crate::MemoryError;
use pseudolearn_abi::json_layout::JsonNodeKind;
use std::borrow::Cow;

pub(super) struct JsonReader<'source> {
    source: &'source str,
    cursor: usize,
}

impl<'source> JsonReader<'source> {
    pub(super) fn new(source: &'source str) -> Self {
        Self { source, cursor: 0 }
    }

    pub(super) fn peek(&mut self) -> Option<u8> {
        while let Some(byte) = self.byte() {
            if !matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
                return Some(byte);
            }
            self.skip();
        }
        None
    }

    pub(super) fn skip(&mut self) {
        self.cursor = self.cursor.saturating_add(1);
    }

    pub(super) fn value(
        &mut self,
    ) -> Result<(JsonNodeKind, Option<Cow<'source, str>>), MemoryError> {
        match self.peek().ok_or(MemoryError::Internal)? {
            b'{' => self.opening(JsonNodeKind::Object),
            b'[' => self.opening(JsonNodeKind::Array),
            b'"' => Ok((JsonNodeKind::String, Some(Cow::Owned(self.string()?)))),
            b't' => self.literal("true", JsonNodeKind::Boolean),
            b'f' => self.literal("false", JsonNodeKind::Boolean),
            b'n' => self.literal("null", JsonNodeKind::Null),
            _ => Ok((JsonNodeKind::Number, Some(Cow::Borrowed(self.number()?)))),
        }
    }

    pub(super) fn key(&mut self) -> Result<String, MemoryError> {
        if self.peek() != Some(b'"') {
            return Err(MemoryError::Internal);
        }
        let key = self.string()?;
        if self.peek() != Some(b':') {
            return Err(MemoryError::Internal);
        }
        self.skip();
        Ok(key)
    }

    fn byte(&self) -> Option<u8> {
        self.source.as_bytes().get(self.cursor).copied()
    }

    fn opening(
        &mut self,
        kind: JsonNodeKind,
    ) -> Result<(JsonNodeKind, Option<Cow<'source, str>>), MemoryError> {
        self.skip();
        Ok((kind, None))
    }

    fn literal(
        &mut self,
        word: &'static str,
        kind: JsonNodeKind,
    ) -> Result<(JsonNodeKind, Option<Cow<'source, str>>), MemoryError> {
        let end = self.cursor.saturating_add(word.len());
        if self.source.get(self.cursor..end) != Some(word) {
            return Err(MemoryError::Internal);
        }
        self.cursor = end;
        let text = (kind == JsonNodeKind::Boolean).then_some(Cow::Borrowed(word));
        Ok((kind, text))
    }

    fn number(&mut self) -> Result<&'source str, MemoryError> {
        let start = self.cursor;
        while self
            .byte()
            .is_some_and(|byte| matches!(byte, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'))
        {
            self.skip();
        }
        match self.source.get(start..self.cursor) {
            Some(token) if !token.is_empty() => Ok(token),
            _ => Err(MemoryError::Internal),
        }
    }

    fn string(&mut self) -> Result<String, MemoryError> {
        let start = self.cursor;
        self.skip();
        let mut escaped = false;
        while let Some(byte) = self.byte() {
            self.skip();
            match (escaped, byte) {
                (true, _) => escaped = false,
                (false, b'\\') => escaped = true,
                (false, b'"') => return decode(self.source.get(start..self.cursor)),
                _ => {}
            }
        }
        Err(MemoryError::Internal)
    }
}

fn decode(quoted: Option<&str>) -> Result<String, MemoryError> {
    serde_json::from_str(quoted.ok_or(MemoryError::Internal)?).map_err(|_| MemoryError::Internal)
}
