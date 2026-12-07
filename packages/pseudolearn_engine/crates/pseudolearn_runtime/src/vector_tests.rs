use crate::collection::{self, buffer};
use crate::{CollectionWords, Heap, MemoryError, MemoryOptions, VectorLayout, new_vector};
use pseudolearn_abi::vector_layout::{COLLECTION_REFERENCES_OFFSET, COLLECTION_SCALARS_OFFSET};

#[test]
fn growth_releases_the_replaced_buffers() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let layout = VectorLayout {
        scalar_words: 1,
        reference_words: 1,
        type_identity: 0,
    };
    let handle = new_vector(&mut heap, layout, &[])?;
    let mut replaced = Vec::new();
    for index in 0..5 {
        let value = CollectionWords {
            scalars: vec![u64::try_from(index).unwrap_or(0)],
            references: vec![crate::Handle(0)],
        };
        replaced.push(buffer(&heap, handle, COLLECTION_SCALARS_OFFSET)?);
        replaced.push(buffer(&heap, handle, COLLECTION_REFERENCES_OFFSET)?);
        super::vector_insert(&mut heap, handle, (index, value), &[handle])?;
    }
    assert_eq!(collection::capacity(&heap, handle)?, 8);
    let live = [
        buffer(&heap, handle, COLLECTION_SCALARS_OFFSET)?,
        buffer(&heap, handle, COLLECTION_REFERENCES_OFFSET)?,
    ];
    for stale in replaced
        .iter()
        .filter(|stale| !stale.is_absent() && !live.contains(stale))
    {
        assert_eq!(heap.block(*stale), Err(MemoryError::Internal));
    }
    assert_eq!(super::vector_get(&heap, handle, 4)?.scalars, vec![4]);
    Ok(())
}
