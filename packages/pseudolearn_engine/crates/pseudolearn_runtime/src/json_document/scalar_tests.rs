use super::{JsonScalar, new_json_document, new_json_scalar};
use crate::{Heap, MemoryError, MemoryOptions};

fn assert_matches_document(scalar: JsonScalar<'_>, compact: &str) -> Result<(), MemoryError> {
    let mut direct_heap = Heap::new(MemoryOptions::default());
    let mut parsed_heap = Heap::new(MemoryOptions::default());
    let direct = new_json_scalar(&mut direct_heap, scalar, &[])?;
    let parsed = new_json_document(&mut parsed_heap, compact, &[])?;
    assert_eq!(direct, parsed);
    assert_eq!(direct_heap, parsed_heap);
    Ok(())
}

#[test]
fn scalar_constructors_produce_identical_heaps_to_document_parsing() -> Result<(), MemoryError> {
    assert_matches_document(JsonScalar::Null, "null")?;
    assert_matches_document(JsonScalar::Boolean(true), "true")?;
    assert_matches_document(JsonScalar::Boolean(false), "false")?;
    assert_matches_document(JsonScalar::Integer(0), "0")?;
    assert_matches_document(JsonScalar::Integer(i64::MIN), &i64::MIN.to_string())?;
    assert_matches_document(JsonScalar::Integer(i64::MAX), &i64::MAX.to_string())?;
    assert_matches_document(JsonScalar::Real(0.0), "0.0")?;
    assert_matches_document(JsonScalar::Real(-0.0), "-0.0")?;
    assert_matches_document(JsonScalar::Real(1e21), "1e+21")?;
    assert_matches_document(JsonScalar::Real(5e-324), "5e-324")?;
    assert_matches_document(JsonScalar::Text(""), "\"\"")?;
    assert_matches_document(JsonScalar::Text("hola \"ñ\"\n"), r#""hola \"ñ\"\n""#)?;
    assert_matches_document(JsonScalar::EmptyArray, "[]")?;
    assert_matches_document(JsonScalar::EmptyObject, "{}")?;
    Ok(())
}

#[test]
fn non_finite_real_fails_with_internal_without_allocating() {
    let mut heap = Heap::new(MemoryOptions::default());
    let snapshot = heap.clone();
    assert_eq!(
        new_json_scalar(&mut heap, JsonScalar::Real(f64::NAN), &[]),
        Err(MemoryError::Internal)
    );
    assert_eq!(
        new_json_scalar(&mut heap, JsonScalar::Real(f64::INFINITY), &[]),
        Err(MemoryError::Internal)
    );
    assert_eq!(heap, snapshot);
}
