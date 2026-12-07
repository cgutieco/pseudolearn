use super::VmTrap;
use crate::evaluate::{INVALID_BYTECODE, RESOURCES_EXHAUSTED};

#[test]
fn a_catalogued_code_is_kept_as_is() {
    assert_eq!(
        VmTrap::new("cellLimitExceeded", None).code,
        "cellLimitExceeded"
    );
    assert_eq!(
        VmTrap::new(RESOURCES_EXHAUSTED, None).code,
        RESOURCES_EXHAUSTED
    );
}

#[test]
fn an_uncatalogued_name_becomes_an_internal_fault() {
    assert_eq!(VmTrap::new(INVALID_BYTECODE, None).code, "internalFault");
    assert_eq!(VmTrap::new("missingEntryPoint", None).code, "internalFault");
    assert_eq!(VmTrap::new("resourceLimit", None).code, "internalFault");
}

#[test]
fn an_empty_name_becomes_an_internal_fault() {
    assert_eq!(VmTrap::new("", None).code, "internalFault");
}
