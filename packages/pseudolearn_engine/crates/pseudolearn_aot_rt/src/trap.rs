use crate::context::AotRuntimeContext;
use crate::guard::run_entry;
use pseudolearn_diagnostics::DiagnosticCode;
use pseudolearn_library::LibraryError;
use pseudolearn_runtime::{ArithmeticError, MemoryError};

pub(crate) struct Trap {
    pub(crate) code: Option<DiagnosticCode>,
    pub(crate) arguments: Vec<(String, String)>,
    pub(crate) related: Vec<crate::fault::SourceRange>,
}

impl Trap {
    pub(crate) fn named(name: &str) -> Self {
        Self::with_code(DiagnosticCode::from_name(name).unwrap_or(DiagnosticCode::InternalFault))
    }

    pub(crate) fn with_code(code: DiagnosticCode) -> Self {
        Self {
            code: Some(code),
            arguments: Vec::new(),
            related: Vec::new(),
        }
    }

    pub(crate) fn argument(mut self, name: &str, value: impl ToString) -> Self {
        self.arguments.push((name.to_owned(), value.to_string()));
        self
    }

    pub(crate) fn resources_exhausted() -> Self {
        Self::with_code(DiagnosticCode::ExecutionResourcesExhausted)
    }

    pub(crate) fn exhausted_input() -> Self {
        Self {
            code: None,
            arguments: Vec::new(),
            related: Vec::new(),
        }
    }
}

impl From<MemoryError> for Trap {
    fn from(error: MemoryError) -> Self {
        Self::with_code(memory_code(error))
    }
}

pub(crate) fn memory_code(error: MemoryError) -> DiagnosticCode {
    match error {
        MemoryError::Resource => DiagnosticCode::ExecutionResourcesExhausted,
        MemoryError::Internal => DiagnosticCode::InternalFault,
        MemoryError::CellLimit => DiagnosticCode::CellLimitExceeded,
        MemoryError::NegativeSize => DiagnosticCode::NegativeArraySize,
        MemoryError::IndexOutOfRange => DiagnosticCode::ArrayIndexOutOfRange,
        MemoryError::Uninitialized => DiagnosticCode::UninitializedVariableRead,
        MemoryError::StringPositionOutOfRange => DiagnosticCode::StringPositionOutOfRange,
        MemoryError::BytesRangeOutOfBounds => DiagnosticCode::BytesRangeOutOfBounds,
        MemoryError::EmptySeparator => DiagnosticCode::EmptySeparator,
        MemoryError::DecimalPlacesOutOfRange => DiagnosticCode::DecimalPlacesOutOfRange,
        MemoryError::InvalidPaddingText => DiagnosticCode::InvalidPaddingText,
        MemoryError::PaddingWidthOutOfRange => DiagnosticCode::PaddingWidthOutOfRange,
        MemoryError::JsonKindMismatch => DiagnosticCode::JsonKindMismatch,
        MemoryError::MissingDictionaryKey => DiagnosticCode::MissingDictionaryKey,
        MemoryError::CollectionLimit => DiagnosticCode::CollectionLimitExceeded,
        MemoryError::CollectionVersion => DiagnosticCode::CollectionVersionExhausted,
        MemoryError::CollectionModified => DiagnosticCode::CollectionModifiedDuringIteration,
    }
}

impl From<ArithmeticError> for Trap {
    fn from(error: ArithmeticError) -> Self {
        Self::with_code(arithmetic_code(error))
    }
}

pub(crate) fn arithmetic_code(error: ArithmeticError) -> DiagnosticCode {
    match error {
        ArithmeticError::DivisionByZero => DiagnosticCode::DivisionByZero,
        ArithmeticError::IntegerOverflow => DiagnosticCode::IntegerOverflow,
        ArithmeticError::NegativeExponent => DiagnosticCode::NegativeIntegerExponent,
        ArithmeticError::NonFiniteRealResult => DiagnosticCode::NonFiniteRealResult,
    }
}

impl From<LibraryError> for Trap {
    fn from(error: LibraryError) -> Self {
        Self::with_code(library_code(error))
    }
}

pub(crate) fn library_code(error: LibraryError) -> DiagnosticCode {
    match error {
        LibraryError::Arithmetic(arithmetic) => arithmetic_code(arithmetic),
        LibraryError::NegativeSquareRoot
        | LibraryError::NonFiniteInput
        | LibraryError::NonFiniteResult => DiagnosticCode::NonFiniteRealResult,
        LibraryError::PrecisionExhausted => DiagnosticCode::ExecutionResourcesExhausted,
        LibraryError::InvariantViolated => DiagnosticCode::InternalFault,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_fault(context: *mut AotRuntimeContext, site: u32) -> u32 {
    run_entry(context, site, |entry| {
        let code = entry.engine.site_code(site)?;
        let mut trap = Trap::with_code(code);
        if code.as_str() == "invalidCharacterCode" {
            trap = trap.argument(
                "code",
                i64::from_ne_bytes(entry.context.result_word.to_ne_bytes()),
            );
        }
        Err(trap)
    })
}
