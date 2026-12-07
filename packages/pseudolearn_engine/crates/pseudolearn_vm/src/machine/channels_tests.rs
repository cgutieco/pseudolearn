use super::channel_fault;
use pseudolearn_diagnostics::DiagnosticCode;
use pseudolearn_runtime::ChannelError;

#[test]
fn channel_errors_raised_by_programs_map_to_catalogued_codes() {
    for error in [
        ChannelError::InvalidCapacity,
        ChannelError::CapacityExceeded,
        ChannelError::IdentityExhausted,
    ] {
        assert!(
            DiagnosticCode::from_name(channel_fault(error)).is_some(),
            "{error:?}"
        );
    }
    assert_eq!(
        channel_fault(ChannelError::IdentityExhausted),
        "executionResourcesExhausted"
    );
}

#[test]
fn malformed_channel_operations_are_internal_after_normalization() {
    for error in [
        ChannelError::UnknownChannel,
        ChannelError::InsufficientBranches,
    ] {
        assert_eq!(
            crate::VmTrap::new(channel_fault(error), None).code,
            "internalFault"
        );
    }
}
