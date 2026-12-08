use pseudolearn_host::{LocalZoneTransport, PhysicalHost, wall_clock_nanos};
use pseudolearn_runtime::{DateTimeValue, HostReply, HostValue, IoError};

pub(crate) fn typed_reply(host: &PhysicalHost, operation: &str) -> Option<HostReply> {
    match operation {
        "clock_now" => Some(clock_now_reply(host)),
        "clock_local_now" => Some(clock_local_now_reply(host)),
        _ => None,
    }
}

fn clock_now_reply(host: &PhysicalHost) -> HostReply {
    if host.is_cancelled() {
        return interrupted();
    }
    match wall_clock_nanos() {
        Ok(nanos) => HostReply::Committed(HostValue::Integer(nanos)),
        Err(_) => interrupted(),
    }
}

fn clock_local_now_reply(host: &PhysicalHost) -> HostReply {
    if host.is_cancelled() {
        return interrupted();
    }
    match wall_clock_nanos() {
        Ok(nanos) => clock_local_reply_at(
            nanos,
            crate::capabilities::installed_transports().local_zone,
        ),
        Err(_) => interrupted(),
    }
}

pub(crate) fn clock_local_reply_at(
    nanos: i64,
    local_zone: Option<LocalZoneTransport>,
) -> HostReply {
    let Some(transport) = local_zone else {
        return interrupted();
    };
    match transport(nanos) {
        Ok(offset_seconds) => HostReply::Committed(HostValue::DateTime(DateTimeValue {
            nanos,
            offset_seconds,
        })),
        Err(_) => interrupted(),
    }
}

fn interrupted() -> HostReply {
    HostReply::failure(IoError::from_kind(
        pseudolearn_abi::IoErrorKind::Interrupted,
    ))
}
