use crate::guard::borrow_slice_mut;

#[test]
fn borrow_slice_mut_handles_null_empty_and_writes() {
    let null_result = borrow_slice_mut::<u64>(std::ptr::null_mut(), 2);
    assert!(null_result.is_none());

    let empty = borrow_slice_mut::<u64>(std::ptr::null_mut(), 0);
    assert_eq!(empty.map(|slice| slice.len()), Some(0));

    let mut storage = [10_u64, 20, 30];
    if let Some(slice) = borrow_slice_mut(storage.as_mut_ptr(), storage.len())
        && let Some(middle) = slice.get_mut(1)
    {
        *middle = 99;
    }
    assert_eq!(storage, [10, 99, 30]);
}
