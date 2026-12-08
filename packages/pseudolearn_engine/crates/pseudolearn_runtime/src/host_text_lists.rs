use crate::{Heap, MemoryError};
use pseudolearn_abi::{Handle, VectorLayout};

pub(super) fn text_list(heap: &Heap, handle: Handle) -> Result<Vec<String>, MemoryError> {
    let layout = crate::collection_layout(heap, handle)?;
    if layout.scalar_words != 0 || layout.reference_words != 1 {
        return Err(MemoryError::Internal);
    }
    let length = crate::collection_length(heap, handle)?;
    let texts = (0..length)
        .map(|index| {
            let value = crate::vector_get(heap, handle, i64::from(index))?;
            let text = value
                .references
                .first()
                .copied()
                .ok_or(MemoryError::Internal)?;
            crate::text_content(heap, text)
        })
        .collect::<Result<Vec<&str>, MemoryError>>()?;
    ensure_within_text_budget(heap, &texts)?;
    Ok(texts.into_iter().map(str::to_owned).collect())
}

fn ensure_within_text_budget(heap: &Heap, texts: &[&str]) -> Result<(), MemoryError> {
    let maximum = crate::maximum_text_points(heap);
    let mut total = 0_u64;
    for text in texts {
        let points = u64::try_from(text.chars().count()).map_err(|_| MemoryError::Resource)?;
        total = total.checked_add(points).ok_or(MemoryError::CellLimit)?;
        if total > maximum {
            return Err(MemoryError::CellLimit);
        }
    }
    Ok(())
}

pub(super) fn text_vector(
    heap: &mut Heap,
    texts: &[String],
    allocation: (&[Handle], u32),
) -> Result<Handle, MemoryError> {
    let (roots, type_identity) = allocation;
    let layout = VectorLayout {
        scalar_words: 0,
        reference_words: 1,
        type_identity,
    };
    let vector = crate::new_vector(heap, layout, roots)?;
    let mut retained = roots.to_vec();
    retained.push(vector);
    for (index, text) in texts.iter().enumerate() {
        let text = crate::new_text(heap, text, false, &retained)?;
        crate::vector_insert(
            heap,
            vector,
            (
                i64::try_from(index).map_err(|_| MemoryError::Resource)?,
                crate::CollectionWords {
                    scalars: Vec::new(),
                    references: vec![text],
                },
            ),
            &retained,
        )?;
    }
    Ok(vector)
}
