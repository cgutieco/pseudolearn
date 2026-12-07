use crate::host_session_record::{
    CachedRequest, check_virtual_requested, record_requested, request_arguments, resolved_digest,
};
use crate::{
    EffectRecord, EffectSession, HostCapability, HostEffectProvider, HostEffectRequest, HostReply,
    HostValue, IoError, ReplayError,
};
use pseudolearn_abi::EffectOperation;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PendingHostEffect {
    request: HostEffectRequest,
    operation: &'static EffectOperation,
    rejected: Option<IoError>,
    previous_status: crate::ReproducibilityStatus,
    recorded: bool,
    phase: crate::EffectPhase,
    cached_request: CachedRequest,
}

pub fn configure_host_authority(
    session: &mut EffectSession,
    host: Option<&serde_json::Value>,
) -> Result<(), IoError> {
    session.secrets = crate::secret_policy::SecretPolicy::from_host(host)?;
    Ok(())
}

pub fn configure_network_limits(session: &mut EffectSession, limits: crate::NetworkLimits) {
    session.authority.network_limits = limits;
}

pub fn validate_host_request(
    session: &EffectSession,
    operation: &EffectOperation,
    request: &mut HostEffectRequest,
) -> Result<(), IoError> {
    crate::effect_authority::prepare(&mut session.authority.clone(), operation, request)
}

pub fn pending_host_rejection(session: &EffectSession) -> Option<IoError> {
    session
        .pending
        .as_ref()
        .and_then(|pending| pending.rejected)
}

pub fn begin_host_effect(
    session: &mut EffectSession,
    operation: &'static EffectOperation,
    invocation: (Option<HostCapability>, Vec<HostValue>),
    source: u32,
) -> Result<HostEffectRequest, ReplayError> {
    let (request, rejected) = prepare_request(session, operation, invocation, source)?;
    let previous_status = session.tape.status;
    let recorded = record_requested(session, &request, operation)?;
    let returned = request.clone();
    session.pending = Some(PendingHostEffect {
        request,
        operation,
        rejected,
        previous_status,
        recorded,
        phase: crate::EffectPhase::Requested,
        cached_request: CachedRequest::default(),
    });
    Ok(returned)
}

fn begin_recorded(
    session: &mut EffectSession,
    operation: &'static EffectOperation,
    invocation: (Option<HostCapability>, Vec<HostValue>),
    source: u32,
) -> Result<u64, ReplayError> {
    let (request, rejected) = prepare_request(session, operation, invocation, source)?;
    let sequence = request.effect_seq;
    let previous_status = session.tape.status;
    let cached_request = check_virtual_requested(session, &request, operation)?;
    session.pending = Some(PendingHostEffect {
        request,
        operation,
        rejected,
        previous_status,
        recorded: false,
        phase: crate::EffectPhase::Requested,
        cached_request,
    });
    Ok(sequence)
}

fn prepare_request(
    session: &mut EffectSession,
    operation: &'static EffectOperation,
    (receiver, arguments): (Option<HostCapability>, Vec<HostValue>),
    source: u32,
) -> Result<(HostEffectRequest, Option<IoError>), ReplayError> {
    if session.pending.is_some() {
        return Err(ReplayError::Divergence);
    }
    let mut request = HostEffectRequest {
        effect_seq: session.next_request_sequence()?,
        operation: operation.identity.to_owned(),
        receiver,
        arguments,
        result_capability: None,
        source_node_id: source,
    };
    let rejected =
        crate::effect_authority::prepare(&mut session.authority, operation, &mut request).err();
    Ok((request, rejected))
}

pub fn resolve_host_effect(
    session: &mut EffectSession,
    sequence: u64,
    reply: HostReply,
) -> Result<HostReply, ReplayError> {
    let (operation, reply) = validate_pending_reply(session, sequence, reply)?;
    if session.replay.is_some() {
        return resolve_replayed(session, sequence, operation, reply);
    }
    resolve_recorded(session, sequence, operation, reply)
}

fn validate_pending_reply(
    session: &EffectSession,
    sequence: u64,
    reply: HostReply,
) -> Result<(&'static EffectOperation, HostReply), ReplayError> {
    let pending = session.pending.as_ref().ok_or(ReplayError::Divergence)?;
    if pending.request.effect_seq != sequence {
        return Err(ReplayError::Divergence);
    }
    pending.phase.resolve()?;
    let operation = pending.operation;
    let reply = pending.rejected.map(HostReply::failure).unwrap_or(reply);
    let reply = normalize_network_reply(&pending.request, reply);
    crate::host_validation::reply(operation, &pending.request, &reply)?;
    Ok((operation, reply))
}

fn resolve_replayed(
    session: &mut EffectSession,
    sequence: u64,
    operation: &'static EffectOperation,
    reply: HostReply,
) -> Result<HostReply, ReplayError> {
    let bytes = serde_json::to_vec(&reply).map_err(|_| ReplayError::CorruptedTape)?;
    let (arguments, source_node_id) = {
        let pending = session.pending.as_ref().ok_or(ReplayError::Divergence)?;
        (
            request_arguments(&pending.request)?,
            pending.request.source_node_id,
        )
    };
    let bytes = session.resolve_at(
        sequence,
        EffectRecord {
            capability_kind: crate::TapeLabel::Static(operation.capability_family()),
            operation: crate::TapeLabel::Static(operation.identity),
            arguments,
            source_node_id,
        },
        (bytes, reply.outcome()),
    )?;
    let reply: HostReply =
        serde_json::from_slice(&bytes).map_err(|_| ReplayError::CorruptedTape)?;
    if let Some(pending) = session.pending.take() {
        settle_authority(session, &pending.request, &reply);
    }
    Ok(reply)
}

fn resolve_recorded(
    session: &mut EffectSession,
    sequence: u64,
    operation: &'static EffectOperation,
    reply: HostReply,
) -> Result<HostReply, ReplayError> {
    let pending_recorded = session
        .pending
        .as_ref()
        .is_some_and(|pending| pending.recorded);
    if !session.tape.accepts_entries() && !pending_recorded {
        return finish_sealed_recorded(session, sequence, reply);
    }
    let bytes = serde_json::to_vec(&reply).map_err(|_| ReplayError::CorruptedTape)?;
    let (digest, secret) = {
        let pending = session.pending.as_ref().ok_or(ReplayError::Divergence)?;
        resolved_digest(
            &session.secrets,
            &pending.request,
            operation,
            (&pending.cached_request, &bytes),
        )?
    };
    let pending = session.pending.take().ok_or(ReplayError::Divergence)?;
    if pending.recorded {
        crate::tape_accounting::pop(&mut session.tape);
        crate::tape_accounting::set_status(&mut session.tape, pending.previous_status);
    }
    let record = EffectRecord {
        capability_kind: crate::TapeLabel::Static(operation.capability_family()),
        operation: crate::TapeLabel::Static(operation.identity),
        arguments: Vec::new(),
        source_node_id: pending.request.source_node_id,
    };
    session.record_entry(sequence, (record, digest, secret), (reply.outcome(), bytes));
    session.sequence = session.sequence.max(sequence);
    settle_authority(session, &pending.request, &reply);
    Ok(reply)
}

fn finish_sealed_recorded(
    session: &mut EffectSession,
    sequence: u64,
    reply: HostReply,
) -> Result<HostReply, ReplayError> {
    session.sequence = session.sequence.max(sequence);
    if let Some(pending) = session.pending.take() {
        settle_authority(session, &pending.request, &reply);
    }
    Ok(reply)
}

fn normalize_network_reply(request: &HostEffectRequest, reply: HostReply) -> HostReply {
    let Some(HostValue::HttpRequest(http_request)) = request.arguments.first() else {
        return reply;
    };
    let HostReply::Committed(HostValue::HttpResponse(response)) = &reply else {
        return reply;
    };
    match crate::network_limits::validate_response(response, http_request) {
        Ok(()) => reply,
        Err(error) => HostReply::failure(error),
    }
}

pub fn perform_host_effect(
    session: &mut EffectSession,
    provider: &mut dyn HostEffectProvider,
    operation: &'static EffectOperation,
    invocation: (Option<HostCapability>, Vec<HostValue>, u32),
) -> Result<HostReply, ReplayError> {
    let (receiver, arguments, source) = invocation;
    let sequence = begin_recorded(session, operation, (receiver, arguments), source)?;
    let reply = if let Some(replay) = session.replay.as_ref() {
        let entry = replay.peek().ok_or(ReplayError::TruncatedTape)?;
        serde_json::from_slice(&entry.payload_bytes).map_err(|_| ReplayError::CorruptedTape)?
    } else if let Some(error) = session
        .pending
        .as_ref()
        .and_then(|pending| pending.rejected)
    {
        HostReply::failure(error)
    } else {
        let request = &session
            .pending
            .as_ref()
            .ok_or(ReplayError::Divergence)?
            .request;
        provider.perform(request)
    };
    resolve_host_effect(session, sequence, reply)
}

fn settle_authority(session: &mut EffectSession, request: &HostEffectRequest, reply: &HostReply) {
    let closed = if matches!(reply, HostReply::Committed(_)) {
        matches!(
            request.operation.as_str(),
            "file_close" | "directory_close" | "network_close"
        )
        .then_some(request.receiver.as_ref())
        .flatten()
    } else {
        request.result_capability.as_ref()
    };
    if let Some(token) = closed.and_then(|token| token.token().ok()) {
        if request.operation == "network_close" {
            session.authority.network_capabilities.remove(&token.slot);
        }
        let _closed = session.authority.table.close(&token);
    }
}
