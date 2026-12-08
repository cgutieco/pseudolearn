use crate::NetworkPolicy;
use crate::physical_error::HostError;
use crate::physical_host::PhysicalHost;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, atomic::AtomicBool};

pub type NetworkTransport = fn(&Value, &NetworkPolicy, Arc<AtomicBool>) -> Value;
pub type LocalZoneTransport = fn(i64) -> Result<i32, HostError>;

#[derive(Clone, Copy, Default)]
pub struct HostTransports {
    pub network: Option<NetworkTransport>,
    pub local_zone: Option<LocalZoneTransport>,
}

impl HostTransports {
    pub fn complete() -> Self {
        Self {
            network: Some(crate::physical_network_send::perform_cancellable),
            local_zone: Some(crate::physical_local_zone::local_offset_seconds),
        }
    }

    pub fn into_host(self, working_directory: PathBuf, arguments: Vec<String>) -> PhysicalHost {
        PhysicalHost::from_transports(working_directory, arguments, self)
    }

    pub fn local_offset_seconds(&self, nanos: i64) -> Result<i32, HostError> {
        let transport = self.local_zone.ok_or(HostError::INTERRUPTED)?;
        transport(nanos)
    }
}
