use pseudolearn_host::{HostTransports, LocalZoneTransport, NetworkTransport};
use std::sync::OnceLock;

static NETWORK_TRANSPORT: OnceLock<NetworkTransport> = OnceLock::new();
static LOCAL_ZONE_TRANSPORT: OnceLock<LocalZoneTransport> = OnceLock::new();

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_enable_network() {
    let _installed =
        NETWORK_TRANSPORT.set(pseudolearn_host::physical_network_send::perform_cancellable);
}

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_enable_local_zone() {
    let _installed = LOCAL_ZONE_TRANSPORT.set(pseudolearn_host::local_offset_seconds);
}

pub fn installed_transports() -> HostTransports {
    HostTransports {
        network: NETWORK_TRANSPORT.get().copied(),
        local_zone: LOCAL_ZONE_TRANSPORT.get().copied(),
    }
}
