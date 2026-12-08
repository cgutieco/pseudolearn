use super::{ExtraRoots, RootSource};
use crate::{Handle, MemoryError};

#[test]
fn slice_root_source_is_the_identity() -> Result<(), MemoryError> {
    let handles = [Handle(3), Handle(7), Handle(11)];
    let mut slice: &[Handle] = &handles;
    let mut collected = Vec::new();
    slice.collect_roots(&mut collected)?;
    assert_eq!(collected, handles);

    let extra = [Handle(19)];
    let mut extended = ExtraRoots {
        base: &handles[..],
        extra: &extra,
    };
    let mut both = Vec::new();
    extended.collect_roots(&mut both)?;
    assert_eq!(both, [Handle(3), Handle(7), Handle(11), Handle(19)]);
    Ok(())
}
