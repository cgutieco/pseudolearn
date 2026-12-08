use super::vector_sort_natural;
use crate::{
    CollectionWords, Handle, Heap, MemoryError, MemoryOptions, NaturalSortKind, VectorLayout,
    new_text, new_vector, text_content, vector_begin_sort, vector_get, vector_insert,
};

fn int_vector(heap: &mut Heap, values: &[i64]) -> Result<Handle, MemoryError> {
    let handle = new_vector(
        heap,
        VectorLayout {
            scalar_words: 1,
            reference_words: 0,
            type_identity: 0,
        },
        &[],
    )?;
    for (index, value) in values.iter().enumerate() {
        let word = u64::from_ne_bytes(value.to_ne_bytes());
        vector_insert(
            heap,
            handle,
            (
                i64::try_from(index).map_err(|_| MemoryError::Internal)?,
                CollectionWords {
                    scalars: vec![word],
                    references: Vec::new(),
                },
            ),
            &[handle],
        )?;
    }
    Ok(handle)
}

#[test]
fn sorts_integers_including_extremes_and_rejects_active_sort() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let values = [42, i64::MAX, i64::MIN, 0, -1, 42];
    let handle = int_vector(&mut heap, &values)?;
    vector_sort_natural(&mut heap, handle, NaturalSortKind::Integer, &[handle])?;
    let expected = [i64::MIN, -1, 0, 42, 42, i64::MAX];
    for (index, want) in expected.iter().enumerate() {
        let word = *vector_get(
            &heap,
            handle,
            i64::try_from(index).map_err(|_| MemoryError::Internal)?,
        )?
        .scalars
        .first()
        .ok_or(MemoryError::Internal)?;
        assert_eq!(i64::from_ne_bytes(word.to_ne_bytes()), *want);
    }
    vector_begin_sort(&mut heap, handle)?;
    assert_eq!(
        vector_sort_natural(&mut heap, handle, NaturalSortKind::Integer, &[handle]),
        Err(MemoryError::CollectionModified)
    );
    Ok(())
}

#[test]
fn preserves_negative_zero_order_bit_for_bit() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let handle = new_vector(
        &mut heap,
        VectorLayout {
            scalar_words: 1,
            reference_words: 0,
            type_identity: 0,
        },
        &[],
    )?;
    for (index, value) in [0.0_f64, -0.0_f64, 1.0_f64].iter().enumerate() {
        vector_insert(
            &mut heap,
            handle,
            (
                i64::try_from(index).map_err(|_| MemoryError::Internal)?,
                CollectionWords {
                    scalars: vec![value.to_bits()],
                    references: Vec::new(),
                },
            ),
            &[handle],
        )?;
    }
    vector_sort_natural(&mut heap, handle, NaturalSortKind::Real, &[handle])?;
    assert_eq!(
        vector_get(&heap, handle, 0)?.scalars,
        vec![0.0_f64.to_bits()]
    );
    assert_eq!(
        vector_get(&heap, handle, 1)?.scalars,
        vec![(-0.0_f64).to_bits()]
    );
    assert_eq!(
        vector_get(&heap, handle, 2)?.scalars,
        vec![1.0_f64.to_bits()]
    );
    Ok(())
}

#[test]
fn sorts_multibyte_strings_by_code_point_order() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let handle = new_vector(
        &mut heap,
        VectorLayout {
            scalar_words: 0,
            reference_words: 1,
            type_identity: 0,
        },
        &[],
    )?;
    for (index, text) in ["ñandú", "casa", "casas", "z"].iter().enumerate() {
        let word = new_text(&mut heap, text, false, &[handle])?;
        vector_insert(
            &mut heap,
            handle,
            (
                i64::try_from(index).map_err(|_| MemoryError::Internal)?,
                CollectionWords {
                    scalars: Vec::new(),
                    references: vec![word],
                },
            ),
            &[handle, word],
        )?;
    }
    vector_sort_natural(&mut heap, handle, NaturalSortKind::String, &[handle])?;
    let expected = ["casa", "casas", "z", "ñandú"];
    for (index, want) in expected.iter().enumerate() {
        let text_handle = *vector_get(
            &heap,
            handle,
            i64::try_from(index).map_err(|_| MemoryError::Internal)?,
        )?
        .references
        .first()
        .ok_or(MemoryError::Internal)?;
        assert_eq!(text_content(&heap, text_handle)?, *want);
    }
    Ok(())
}

#[test]
fn respects_exact_cell_limit_threshold() -> Result<(), MemoryError> {
    let mut exact = Heap::new(MemoryOptions {
        cells: 12,
        ..MemoryOptions::default()
    });
    let handle = int_vector(&mut exact, &[3, 1, 2])?;
    vector_sort_natural(&mut exact, handle, NaturalSortKind::Integer, &[handle])?;
    let mut tight = Heap::new(MemoryOptions {
        cells: 11,
        ..MemoryOptions::default()
    });
    let tight_handle = int_vector(&mut tight, &[3, 1, 2])?;
    assert_eq!(
        vector_sort_natural(
            &mut tight,
            tight_handle,
            NaturalSortKind::Integer,
            &[tight_handle]
        ),
        Err(MemoryError::CellLimit)
    );
    Ok(())
}
