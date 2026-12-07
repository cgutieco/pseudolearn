use crate::effect_channel::EffectChannel;
use pseudolearn_runtime::{
    EffectSession, EffectTape, ExecutionIdentity, NetworkLimits, configure_host_authority,
    configure_network_limits,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::borrow::Cow;
use std::io::{BufWriter, Write};
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectInput {
    host: Option<Value>,
    identity: ExecutionIdentity,
    max_tape_bytes: Option<usize>,
    tape: Option<EffectTape>,
}

impl EffectInput {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }

    pub fn into_channel(self, arguments: Vec<String>) -> Result<EffectChannel, String> {
        let Self {
            host,
            identity,
            max_tape_bytes,
            tape,
        } = self;
        let maximum =
            max_tape_bytes.unwrap_or(pseudolearn_runtime::tape_privacy::DEFAULT_MAX_TAPE_BYTES);
        let replaying = tape.is_some();
        let mut session = match tape {
            Some(tape) => EffectSession::from_tape(tape, &identity)
                .map_err(|error| error.code().to_owned())?,
            None => EffectSession::new(identity, maximum),
        };
        configure_host_authority(&mut session, host.as_ref())
            .map_err(|error| error.code().to_owned())?;
        let limits = network_limits(&session);
        let pending_network = limits.pending;
        configure_network_limits(&mut session, limits);
        let cancel_on_effect = host
            .as_ref()
            .and_then(|host| host.get("cancel_on_awaiting_effect"))
            .and_then(Value::as_u64);
        let provider = match host.as_ref().filter(|_| !replaying) {
            Some(host) => crate::effect_channel::AotHostProvider::from_value(host)
                .map_err(|error| error.code().to_owned())?,
            None => crate::effect_channel::program_host(arguments),
        };
        let delivery_order = delivery_order_of(&session, host.as_ref(), replaying);
        let mut channel = EffectChannel::new(session, provider);
        channel.cancel_on_effect = cancel_on_effect;
        channel.delivery_order = delivery_order;
        channel.pending_network = pending_network;
        channel.merged_errors = true;
        Ok(channel)
    }
}

fn delivery_order_of(session: &EffectSession, host: Option<&Value>, replaying: bool) -> Vec<u64> {
    if replaying {
        return pseudolearn_runtime::delivery_order(session.tape());
    }
    host.and_then(|host| host.get("orden_entrega"))
        .and_then(Value::as_array)
        .map(|order| order.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default()
}

fn network_limits(session: &EffectSession) -> NetworkLimits {
    let defaults = NetworkLimits::default();
    let configured = &session.tape().identity.limits;
    NetworkLimits {
        body_bytes: configured
            .get("max_http_body_bytes")
            .copied()
            .unwrap_or(defaults.body_bytes),
        wire_bytes: configured
            .get("max_http_wire_bytes")
            .copied()
            .unwrap_or(defaults.wire_bytes),
        header_bytes: configured
            .get("max_http_header_bytes")
            .copied()
            .unwrap_or(defaults.header_bytes),
        headers: configured
            .get("max_http_headers")
            .copied()
            .unwrap_or(defaults.headers),
        pending: configured
            .get("max_pending_network")
            .copied()
            .unwrap_or(defaults.pending),
        timeout_nanos: configured
            .get("max_http_timeout_nanos")
            .copied()
            .unwrap_or(defaults.timeout_nanos),
    }
}

#[derive(Serialize)]
pub struct EffectOutput<'tape> {
    tape: Cow<'tape, EffectTape>,
    host_calls: u64,
    open_resources: usize,
    replay_error: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    cancelled: bool,
    #[serde(skip_serializing_if = "is_success")]
    exit_code: u8,
}

fn is_success(code: &u8) -> bool {
    *code == 0
}

impl EffectOutput<'static> {
    pub fn rejected(code: String) -> Self {
        Self {
            tape: Cow::Owned(EffectChannel::standalone().session().tape().clone()),
            host_calls: 0,
            open_resources: 0,
            replay_error: Some(code),
            cancelled: false,
            exit_code: 0,
        }
    }
}

impl<'tape> EffectOutput<'tape> {
    pub fn from_channel(channel: &'tape EffectChannel) -> Self {
        let (host_calls, open_resources) = channel.host_observation();
        Self {
            tape: Cow::Borrowed(channel.session().tape()),
            host_calls,
            open_resources,
            replay_error: channel.failure().map(|error| error.code().to_owned()),
            cancelled: channel.cancelled,
            exit_code: channel.requested_exit(),
        }
    }

    pub fn write_to<Target: Write>(&self, writer: Target) -> Result<(), serde_json::Error> {
        serde_json::to_writer(writer, self)
    }

    pub fn write_to_path(&self, path: impl AsRef<Path>) -> bool {
        let Ok(file) = std::fs::File::create(path.as_ref()) else {
            return false;
        };
        let mut writer = BufWriter::new(file);
        self.write_to(&mut writer).is_ok() && writer.flush().is_ok()
    }

    pub fn render(&self) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        self.write_to(&mut bytes).ok()?;
        Some(bytes)
    }
}
