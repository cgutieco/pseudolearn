use crate::{
    EffectSession, HostEffectRequest, ReplayError, SecretHandle, TapeDigest, TapeEntry, TapeLabel,
};
use pseudolearn_abi::EffectOperation;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct CachedRequest {
    pub(crate) digest: Option<TapeDigest>,
    pub(crate) arguments: Option<Vec<u8>>,
}

struct PreparedDigest {
    digest: TapeDigest,
    secret: Option<SecretHandle>,
    arguments: Option<Vec<u8>>,
}

pub(crate) fn request_arguments(request: &HostEffectRequest) -> Result<Vec<u8>, ReplayError> {
    serde_json::to_vec(&(
        &request.receiver,
        &request.arguments,
        &request.result_capability,
    ))
    .map_err(|_| ReplayError::CorruptedTape)
}

pub(crate) fn request_digest_streamed(
    request: &HostEffectRequest,
) -> Result<TapeDigest, ReplayError> {
    let mut digest = Sha256::new();
    let mut writer = crate::tape_writers::DigestWriter::new(&mut digest);
    serde_json::to_writer(
        &mut writer,
        &(
            &request.receiver,
            &request.arguments,
            &request.result_capability,
        ),
    )
    .map_err(|_| ReplayError::CorruptedTape)?;
    Ok(TapeDigest::from_sha256(digest.finalize().into()))
}

pub(crate) fn record_requested(
    session: &mut EffectSession,
    request: &HostEffectRequest,
    operation: &'static EffectOperation,
) -> Result<bool, ReplayError> {
    if session.replay.is_some() || !session.tape.accepts_entries() {
        return Ok(false);
    }
    let prepared = prepare_requested_digest(session, request, operation)?;
    let count = session.tape.entries.len();
    session.tape.append(requested_entry(
        session.current_task,
        request,
        operation,
        (prepared.digest, prepared.secret),
    ));
    let recorded = session.tape.entries.len() > count;
    if recorded {
        session.tape.mark_incomplete();
    }
    Ok(recorded)
}

pub(crate) fn check_virtual_requested(
    session: &mut EffectSession,
    request: &HostEffectRequest,
    operation: &'static EffectOperation,
) -> Result<CachedRequest, ReplayError> {
    if session.replay.is_some() || !session.tape.accepts_entries() {
        return Ok(CachedRequest::default());
    }
    let prepared = prepare_requested_digest(session, request, operation)?;
    let cached_digest = prepared.secret.is_none().then(|| prepared.digest.clone());
    let mut entry = requested_entry(
        session.current_task,
        request,
        operation,
        (prepared.digest, prepared.secret),
    );
    if !crate::tape_accounting::requested_fits(&session.tape, &mut entry) {
        crate::tape_accounting::truncate(&mut session.tape);
        return Ok(CachedRequest::default());
    }
    Ok(CachedRequest {
        digest: cached_digest,
        arguments: prepared.arguments,
    })
}

pub(crate) fn resolved_digest(
    secrets: &crate::secret_policy::SecretPolicy,
    request: &HostEffectRequest,
    operation: &EffectOperation,
    (cached, payload): (&CachedRequest, &[u8]),
) -> Result<(TapeDigest, Option<SecretHandle>), ReplayError> {
    if !secrets.needs_arguments(operation.identity) {
        let digest = match cached.digest.as_ref() {
            Some(digest) => digest.clone(),
            None => request_digest_streamed(request)?,
        };
        return Ok((digest, None));
    }
    let owned_arguments;
    let arguments = match cached.arguments.as_deref() {
        Some(slice) => slice,
        None => {
            owned_arguments = request_arguments(request)?;
            &owned_arguments
        }
    };
    let secret = secrets.reference(&request.operation, (arguments, payload));
    let digest = secret
        .as_ref()
        .map(|secret| TapeDigest::from_text(&secret.value_hmac))
        .unwrap_or_else(|| TapeDigest::from_sha256(Sha256::digest(arguments).into()));
    Ok((digest, secret))
}

fn prepare_requested_digest(
    session: &EffectSession,
    request: &HostEffectRequest,
    operation: &EffectOperation,
) -> Result<PreparedDigest, ReplayError> {
    if !session.secrets.needs_arguments(operation.identity) {
        return Ok(PreparedDigest {
            digest: request_digest_streamed(request)?,
            secret: None,
            arguments: None,
        });
    }
    let arguments = request_arguments(request)?;
    let secret = session
        .secrets
        .reference(&request.operation, (&arguments, &[]));
    let digest = secret
        .as_ref()
        .map(|secret| TapeDigest::from_text(&secret.value_hmac))
        .unwrap_or_else(|| TapeDigest::from_sha256(Sha256::digest(&arguments).into()));
    Ok(PreparedDigest {
        digest,
        secret,
        arguments: Some(arguments),
    })
}

fn requested_entry(
    task_id: u64,
    request: &HostEffectRequest,
    operation: &'static EffectOperation,
    (digest, secret): (TapeDigest, Option<SecretHandle>),
) -> TapeEntry {
    TapeEntry {
        effect_seq: request.effect_seq,
        task_id,
        delivery_seq: None,
        source_node_id: request.source_node_id,
        capability_kind: TapeLabel::Static(operation.capability_family()),
        operation: TapeLabel::Static(operation.identity),
        request_digest: digest,
        secret_reference: secret.map(|secret| secret.to_reference_string().into_boxed_str()),
        outcome: TapeLabel::Static("requested"),
        payload_bytes: Vec::new(),
        entry_hash: TapeDigest::from_sha256([0u8; 32]),
    }
}
