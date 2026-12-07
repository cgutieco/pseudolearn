use crate::trap::{Trap, library_code, memory_code};
use pseudolearn_diagnostics::DiagnosticCode;
use pseudolearn_library::LibraryError;
use pseudolearn_runtime::{ArithmeticError, MemoryError};

const ALL_MEMORY_ERRORS: [MemoryError; 17] = [
    MemoryError::Resource,
    MemoryError::Internal,
    MemoryError::CellLimit,
    MemoryError::NegativeSize,
    MemoryError::IndexOutOfRange,
    MemoryError::Uninitialized,
    MemoryError::StringPositionOutOfRange,
    MemoryError::BytesRangeOutOfBounds,
    MemoryError::EmptySeparator,
    MemoryError::DecimalPlacesOutOfRange,
    MemoryError::InvalidPaddingText,
    MemoryError::PaddingWidthOutOfRange,
    MemoryError::JsonKindMismatch,
    MemoryError::MissingDictionaryKey,
    MemoryError::CollectionLimit,
    MemoryError::CollectionVersion,
    MemoryError::CollectionModified,
];

#[test]
fn physical_exhaustion_reports_the_catalogued_resource_code() {
    assert_eq!(
        Trap::from(MemoryError::Resource).code,
        Some(DiagnosticCode::ExecutionResourcesExhausted)
    );
    assert_eq!(
        Trap::resources_exhausted().code,
        Some(DiagnosticCode::ExecutionResourcesExhausted)
    );
}

#[test]
fn only_an_internal_memory_error_becomes_an_internal_fault() {
    let internal: Vec<MemoryError> = ALL_MEMORY_ERRORS
        .into_iter()
        .filter(|error| memory_code(*error) == DiagnosticCode::InternalFault)
        .collect();
    assert_eq!(internal, vec![MemoryError::Internal]);
}

#[test]
fn every_memory_error_maps_to_a_distinct_catalogued_code() {
    let mut names: Vec<&str> = ALL_MEMORY_ERRORS
        .into_iter()
        .map(|error| memory_code(error).as_str())
        .collect();
    assert!(
        names
            .iter()
            .all(|name| DiagnosticCode::from_name(name).is_some())
    );
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), ALL_MEMORY_ERRORS.len());
}

#[test]
fn a_cell_overflow_is_a_cell_limit_and_not_a_resource_failure() {
    assert_eq!(
        memory_code(MemoryError::CellLimit),
        DiagnosticCode::CellLimitExceeded
    );
}

const ALL_LIBRARY_ERRORS: [LibraryError; 6] = [
    LibraryError::Arithmetic(ArithmeticError::DivisionByZero),
    LibraryError::NegativeSquareRoot,
    LibraryError::NonFiniteInput,
    LibraryError::NonFiniteResult,
    LibraryError::PrecisionExhausted,
    LibraryError::InvariantViolated,
];

#[test]
fn exhausted_library_precision_reports_exhausted_resources() {
    assert_eq!(
        Trap::from(LibraryError::PrecisionExhausted).code,
        Some(DiagnosticCode::ExecutionResourcesExhausted)
    );
}

#[test]
fn library_errors_map_to_their_catalogued_codes() {
    assert_eq!(
        library_code(LibraryError::InvariantViolated),
        DiagnosticCode::InternalFault
    );
    for error in [
        LibraryError::NegativeSquareRoot,
        LibraryError::NonFiniteInput,
        LibraryError::NonFiniteResult,
    ] {
        assert_eq!(library_code(error), DiagnosticCode::NonFiniteRealResult);
    }
    assert_eq!(
        Trap::from(LibraryError::Arithmetic(ArithmeticError::DivisionByZero)).code,
        Some(DiagnosticCode::DivisionByZero)
    );
}

#[test]
fn only_a_violated_library_invariant_becomes_an_internal_fault() {
    let internal: Vec<LibraryError> = ALL_LIBRARY_ERRORS
        .into_iter()
        .filter(|error| library_code(*error) == DiagnosticCode::InternalFault)
        .collect();
    assert_eq!(internal, vec![LibraryError::InvariantViolated]);
}
