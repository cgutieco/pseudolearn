#![forbid(unsafe_code)]

use crate::error::CodegenError;
use cranelift_module::{FuncId, Linkage, Module as ClifModule};
use cranelift_object::ObjectModule;
use pseudolearn_ir::{Module, Operand, Operation};

pub const ENABLE_NETWORK_SYMBOL: &str = "rt_aot_enable_network";
pub const ENABLE_LOCAL_ZONE_SYMBOL: &str = "rt_aot_enable_local_zone";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CapabilityKind {
    Network,
    LocalZone,
}

const OPERATION_CAPABILITIES: &[(&str, CapabilityKind)] = &[
    ("network_send", CapabilityKind::Network),
    ("clock_local_now", CapabilityKind::LocalZone),
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct RequiredCapabilities {
    pub(crate) network: bool,
    pub(crate) local_zone: bool,
}

pub(crate) fn required_capabilities(module: &Module) -> RequiredCapabilities {
    let mut required = RequiredCapabilities::default();
    for function in &module.functions {
        for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
            let Some(operation) = function.columns.operation(*instruction) else {
                continue;
            };
            if !matches!(operation, Operation::EffectCall | Operation::EffectAwait) {
                continue;
            }
            if let Some(Operand::Identifier(identity)) =
                function.columns.operands(*instruction).get(1)
            {
                record_operation(identity, &mut required);
            }
        }
    }
    required
}

fn record_operation(identity: &str, required: &mut RequiredCapabilities) {
    let Some((_, kind)) = OPERATION_CAPABILITIES
        .iter()
        .find(|(operation, _)| *operation == identity)
    else {
        return;
    };
    match kind {
        CapabilityKind::Network => required.network = true,
        CapabilityKind::LocalZone => required.local_zone = true,
    }
}

pub(crate) fn declare_installers(
    object: &mut ObjectModule,
    required: RequiredCapabilities,
) -> Result<Vec<FuncId>, CodegenError> {
    let mut installers = Vec::new();
    let signature = object.make_signature();
    if required.network {
        let identifier = object
            .declare_function(ENABLE_NETWORK_SYMBOL, Linkage::Import, &signature)
            .map_err(CodegenError::backend)?;
        installers.push(identifier);
    }
    if required.local_zone {
        let identifier = object
            .declare_function(ENABLE_LOCAL_ZONE_SYMBOL, Linkage::Import, &signature)
            .map_err(CodegenError::backend)?;
        installers.push(identifier);
    }
    Ok(installers)
}

#[cfg(test)]
#[path = "capability_installers_tests.rs"]
mod capability_installers_tests;
