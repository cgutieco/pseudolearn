use super::memory_fault;
use pseudolearn_diagnostics::DiagnosticCode;
use pseudolearn_runtime::MemoryError;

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
fn every_memory_error_maps_to_a_catalogued_code() {
    for error in ALL_MEMORY_ERRORS {
        assert!(
            DiagnosticCode::from_name(memory_fault(error)).is_some(),
            "{error:?}"
        );
    }
}

#[test]
fn physical_exhaustion_maps_to_exhausted_execution_resources() {
    assert_eq!(
        memory_fault(MemoryError::Resource),
        "executionResourcesExhausted"
    );
    assert_eq!(memory_fault(MemoryError::CellLimit), "cellLimitExceeded");
}

#[test]
fn only_an_internal_memory_error_maps_to_an_internal_fault() {
    let internal: Vec<MemoryError> = ALL_MEMORY_ERRORS
        .into_iter()
        .filter(|error| memory_fault(*error) == "internalFault")
        .collect();
    assert_eq!(internal, vec![MemoryError::Internal]);
}
