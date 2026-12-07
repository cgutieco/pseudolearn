use super::ziv::{correctly_rounded, signed_precision};
use crate::LibraryError;

fn deciding_at(
    decisive: u64,
    calls: &mut Vec<u64>,
) -> impl FnMut(u64) -> Result<Option<f64>, LibraryError> + '_ {
    move |precision| {
        calls.push(precision);
        Ok((precision >= decisive).then_some(0.5))
    }
}

#[test]
fn a_first_decisive_attempt_returns_after_one_call() {
    let mut calls = Vec::new();
    assert_eq!(correctly_rounded(deciding_at(128, &mut calls)), Ok(0.5));
    assert_eq!(calls, vec![128]);
}

#[test]
fn precision_doubles_until_the_attempt_decides() {
    let mut calls = Vec::new();
    assert_eq!(correctly_rounded(deciding_at(1024, &mut calls)), Ok(0.5));
    assert_eq!(calls, vec![128, 256, 512, 1024]);
}

#[test]
fn an_undecided_rounding_exhausts_precision_after_the_last_attempt() {
    let mut calls = Vec::new();
    assert_eq!(
        correctly_rounded(deciding_at(u64::MAX, &mut calls)),
        Err(LibraryError::PrecisionExhausted)
    );
    assert_eq!(calls.len(), 8);
    assert_eq!(calls.last(), Some(&16_384));
}

#[test]
fn an_attempt_error_propagates_without_retrying() {
    let mut calls = 0_u32;
    let result = correctly_rounded(|_| {
        calls = calls.saturating_add(1);
        Err(LibraryError::NonFiniteResult)
    });
    assert_eq!(result, Err(LibraryError::NonFiniteResult));
    assert_eq!(calls, 1);
}

#[test]
fn decided_values_keep_finiteness_and_sign() {
    assert_eq!(
        correctly_rounded(|_| Ok(Some(f64::INFINITY))),
        Err(LibraryError::NonFiniteResult)
    );
    assert_eq!(
        correctly_rounded(|_| Ok(Some(-0.0))).map(f64::to_bits),
        Ok((-0.0_f64).to_bits())
    );
}

#[test]
fn an_unrepresentable_precision_saturates_to_the_minimum_exponent() {
    assert_eq!(signed_precision(u64::MAX), i64::MIN);
    assert_eq!(signed_precision(128), -128);
}
