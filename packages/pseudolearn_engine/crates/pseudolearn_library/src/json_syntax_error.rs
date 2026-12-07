#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum JsonSyntaxCode {
    InvalidSyntax,
    UnexpectedEnd,
    DuplicateKey,
    DepthExceeded,
    InvalidEscape,
    TrailingContent,
}

impl JsonSyntaxCode {
    pub(crate) fn wire_name(self) -> &'static str {
        match self {
            Self::InvalidSyntax => "invalidSyntax",
            Self::UnexpectedEnd => "unexpectedEnd",
            Self::DuplicateKey => "duplicateKey",
            Self::DepthExceeded => "depthExceeded",
            Self::InvalidEscape => "invalidEscape",
            Self::TrailingContent => "trailingContent",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct JsonSyntaxError {
    pub(crate) code: JsonSyntaxCode,
    pub(crate) consumed: usize,
}

impl JsonSyntaxError {
    pub(crate) fn consumed(code: JsonSyntaxCode, consumed: usize) -> Self {
        Self { code, consumed }
    }

    pub(crate) fn after_byte(code: JsonSyntaxCode, index: usize) -> Self {
        Self {
            code,
            consumed: index.saturating_add(1),
        }
    }

    pub(crate) fn unexpected_end(text: &str) -> Self {
        Self {
            code: JsonSyntaxCode::UnexpectedEnd,
            consumed: text.len(),
        }
    }
}
