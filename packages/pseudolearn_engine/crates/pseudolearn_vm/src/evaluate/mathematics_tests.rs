use pseudolearn_library::LibraryError;
use pseudolearn_runtime::ArithmeticError;

use super::mathematics::library_fault;

const ALL_LIBRARY_ERRORS: [LibraryError; 6] = [
    LibraryError::Arithmetic(ArithmeticError::DivisionByZero),
    LibraryError::NegativeSquareRoot,
    LibraryError::NonFiniteInput,
    LibraryError::NonFiniteResult,
    LibraryError::PrecisionExhausted,
    LibraryError::InvariantViolated,
];

#[test]
fn exhausted_precision_reports_exhausted_resources() {
    assert_eq!(
        library_fault(LibraryError::PrecisionExhausted),
        "executionResourcesExhausted"
    );
}

#[test]
fn a_violated_invariant_reports_an_internal_fault() {
    assert_eq!(
        library_fault(LibraryError::InvariantViolated),
        "internalFault"
    );
}

#[test]
fn non_finite_errors_report_a_non_finite_real_result() {
    for error in [
        LibraryError::NegativeSquareRoot,
        LibraryError::NonFiniteInput,
        LibraryError::NonFiniteResult,
    ] {
        assert_eq!(library_fault(error), "nonFiniteRealResult");
    }
}

#[test]
fn arithmetic_errors_keep_their_arithmetic_code() {
    assert_eq!(
        library_fault(LibraryError::Arithmetic(ArithmeticError::DivisionByZero)),
        "divisionByZero"
    );
}

#[test]
fn only_a_violated_invariant_becomes_an_internal_fault() {
    let internal: Vec<LibraryError> = ALL_LIBRARY_ERRORS
        .into_iter()
        .filter(|error| library_fault(*error) == "internalFault")
        .collect();
    assert_eq!(internal, vec![LibraryError::InvariantViolated]);
}
