use crate::host_session_record::request_arguments;
use crate::{
    DateTimeValue, EffectSession, ExecutionIdentity, HostCapability, HostEffectProvider,
    HostEffectRequest, HostFailure, HostReply, HostValue, HttpMethod, HttpRequestValue,
    HttpResponseValue, IoError, JsonFailure, JsonResultValue, ReplayError, ReproducibilityStatus,
    begin_host_effect, effect_operation, encode_effect_tape, perform_host_effect,
    resolve_host_effect,
};
use pseudolearn_abi::IoErrorKind;

struct ScriptedProvider {
    replies: std::collections::VecDeque<HostReply>,
}

impl HostEffectProvider for ScriptedProvider {
    fn perform(&mut self, _request: &HostEffectRequest) -> HostReply {
        self.replies
            .pop_front()
            .unwrap_or(HostReply::Committed(HostValue::Integer(0)))
    }

    fn close_all(&mut self) {}
}

fn test_identity() -> ExecutionIdentity {
    ExecutionIdentity {
        limits: Default::default(),
        source_digest: "deadbeef".to_owned(),
        package_graph_digest: "none".to_owned(),
        profile: "es".to_owned(),
        seed: 7,
        statement_limit: None,
    }
}

fn run_legacy_step(
    session: &mut EffectSession,
    operation: &'static pseudolearn_abi::EffectOperation,
    arguments: Vec<HostValue>,
    reply: HostReply,
) -> Result<HostReply, ReplayError> {
    let request = begin_host_effect(session, operation, (None, arguments), 12)?;
    resolve_host_effect(session, request.effect_seq, reply)
}

#[test]
fn synchronous_recording_matches_append_pop_oracle_byte_for_byte() -> Result<(), ReplayError> {
    let clock = effect_operation("clock_now").ok_or(ReplayError::Divergence)?;
    let environment_get = effect_operation("environment_get").ok_or(ReplayError::Divergence)?;
    let steps = [
        (
            clock,
            Vec::new(),
            HostReply::Committed(HostValue::Integer(10)),
        ),
        (
            environment_get,
            vec![HostValue::Text("PUBLIC_VAR".to_owned())],
            HostReply::Committed(HostValue::OptionalText(Some("ok".to_owned()))),
        ),
        (
            environment_get,
            vec![HostValue::Text("API_SECRET".to_owned())],
            HostReply::Committed(HostValue::OptionalText(Some("hidden".to_owned()))),
        ),
        (
            clock,
            Vec::new(),
            HostReply::failure(IoError::from_kind(IoErrorKind::Interrupted)),
        ),
    ];
    let mut legacy = EffectSession::new(test_identity(), 16_384);
    let mut fast = EffectSession::new(test_identity(), 16_384);
    let mut provider = ScriptedProvider {
        replies: steps.iter().map(|(_, _, reply)| reply.clone()).collect(),
    };
    for (operation, arguments, reply) in steps {
        let old = run_legacy_step(&mut legacy, operation, arguments.clone(), reply)?;
        let new = perform_host_effect(&mut fast, &mut provider, operation, (None, arguments, 12))?;
        assert_eq!(old, new);
    }
    assert_eq!(fast.tape(), legacy.tape());
    assert_eq!(
        encode_effect_tape(fast.tape())?,
        encode_effect_tape(legacy.tape())?
    );
    Ok(())
}

#[test]
fn rejected_reply_validation_preserves_pending_effect() -> Result<(), ReplayError> {
    let open_clock = effect_operation("request_clock").ok_or(ReplayError::Divergence)?;
    let mut session = EffectSession::new(test_identity(), 4096);
    let request = begin_host_effect(&mut session, open_clock, (None, Vec::new()), 1)?;
    let capability = request.result_capability.ok_or(ReplayError::Divergence)?;
    let wrong = HostReply::Committed(HostValue::Integer(1));
    assert!(resolve_host_effect(&mut session, request.effect_seq, wrong).is_err());
    let valid = HostReply::Committed(HostValue::Capability(capability));
    let resolved = resolve_host_effect(&mut session, request.effect_seq, valid.clone())?;
    assert_eq!(resolved, valid);
    Ok(())
}

#[test]
fn secret_failure_at_requested_budget_boundary_matches_legacy_truncation() -> Result<(), ReplayError>
{
    let environment_get = effect_operation("environment_get").ok_or(ReplayError::Divergence)?;
    let arguments = vec![HostValue::Text("API_SECRET".to_owned())];
    let failure = HostReply::failure(IoError::from_kind(IoErrorKind::NotFound));
    let mut probe = EffectSession::new(test_identity(), 8192);
    let _ = run_legacy_step(
        &mut probe,
        environment_get,
        arguments.clone(),
        failure.clone(),
    )?;
    let resolved_size = encode_effect_tape(probe.tape())?.len();
    for delta in 0usize..12 {
        let budget = resolved_size.saturating_add(delta);
        let mut legacy = EffectSession::new(test_identity(), budget);
        let mut fast = EffectSession::new(test_identity(), budget);
        let mut provider = ScriptedProvider {
            replies: std::collections::VecDeque::from([failure.clone()]),
        };
        let _ = run_legacy_step(
            &mut legacy,
            environment_get,
            arguments.clone(),
            failure.clone(),
        )?;
        let _ = perform_host_effect(
            &mut fast,
            &mut provider,
            environment_get,
            (None, arguments.clone(), 12),
        )?;
        assert_eq!(fast.tape(), legacy.tape());
    }
    Ok(())
}

#[test]
fn exact_resolved_budget_and_one_byte_less_seal_deterministically() -> Result<(), ReplayError> {
    let environment_get = effect_operation("environment_get").ok_or(ReplayError::Divergence)?;
    let arguments = vec![HostValue::Text("PUBLIC_VAR".to_owned())];
    let reply = HostReply::Committed(HostValue::OptionalText(Some("123456".to_owned())));
    let mut probe = EffectSession::new(test_identity(), 999);
    let mut provider = ScriptedProvider {
        replies: std::collections::VecDeque::from([reply.clone()]),
    };
    let _ = perform_host_effect(
        &mut probe,
        &mut provider,
        environment_get,
        (None, arguments.clone(), 1),
    )?;
    let exact = encode_effect_tape(probe.tape())?.len();

    let mut fits = EffectSession::new(test_identity(), exact);
    let mut fits_provider = ScriptedProvider {
        replies: std::collections::VecDeque::from([reply.clone()]),
    };
    let _ = perform_host_effect(
        &mut fits,
        &mut fits_provider,
        environment_get,
        (None, arguments.clone(), 1),
    )?;
    assert_eq!(fits.tape().status, ReproducibilityStatus::Reproducible);
    assert_eq!(fits.tape().entries().len(), 1);
    assert_eq!(encode_effect_tape(fits.tape())?.len(), exact);

    let mut truncates = EffectSession::new(test_identity(), exact.saturating_sub(1));
    let mut trunc_provider = ScriptedProvider {
        replies: std::collections::VecDeque::from([reply]),
    };
    let _ = perform_host_effect(
        &mut truncates,
        &mut trunc_provider,
        environment_get,
        (None, arguments, 1),
    )?;
    assert_eq!(
        truncates.tape().status,
        ReproducibilityStatus::NonReproducibleTruncated
    );
    assert!(truncates.tape().entries().is_empty());
    Ok(())
}

fn all_host_value_variants() -> Vec<HostValue> {
    let sample_date = DateTimeValue {
        nanos: 1_700_000_000_000_000_000,
        offset_seconds: -18_000,
    };
    let sample_capability = HostCapability {
        slot: 1,
        generation: 2,
        rights: 7,
        kind: 0,
    };
    vec![
        HostValue::Integer(-42),
        HostValue::Real(f64::to_bits(3.25)),
        HostValue::Boolean(true),
        HostValue::Text("hola".to_owned()),
        HostValue::Bytes(vec![0, 1, 255]),
        HostValue::TextList(vec!["a".to_owned(), "b".to_owned()]),
        HostValue::JsonValue("{\"a\":1}".to_owned()),
        HostValue::JsonResult(JsonResultValue::Value("null".to_owned())),
        HostValue::JsonResult(JsonResultValue::Error(JsonFailure {
            code: "jsonSyntax".to_owned(),
            line: 1,
            column: 2,
        })),
        HostValue::JsonKind(3),
        HostValue::OptionalBoolean(Some(false)),
        HostValue::OptionalInteger(Some(9)),
        HostValue::OptionalReal(Some(f64::to_bits(-0.0))),
        HostValue::OptionalText(Some("opt".to_owned())),
        HostValue::OptionalJsonValue(None),
        HostValue::Capability(sample_capability),
        HostValue::HttpMethod(HttpMethod::Post),
        HostValue::HttpRequest(sample_http_request()),
        HostValue::HttpResponse(HttpResponseValue {
            status: 200,
            headers: vec![("content-type".to_owned(), "text/plain".to_owned())],
            body: b"ok".to_vec(),
            final_url: "https://example.test/".to_owned(),
        }),
        HostValue::DateTime(sample_date),
        HostValue::OptionalDateTime(Some(sample_date)),
    ]
}

fn sample_http_request() -> HttpRequestValue {
    HttpRequestValue {
        method: HttpMethod::Get,
        url: "https://example.test/".to_owned(),
        headers: vec![("accept".to_owned(), "*/*".to_owned())],
        body: Some(b"body".to_vec()),
        response_limit: Some(1024),
        timeout_nanos: Some(5_000),
        effective_response_limit: Some(1024),
        effective_timeout_nanos: Some(5_000),
        wire_limit: Some(2048),
        header_bytes_limit: Some(512),
        headers_limit: Some(16),
    }
}

#[test]
fn host_reply_and_request_arguments_round_trip_every_variant() -> Result<(), ReplayError> {
    for variant in all_host_value_variants() {
        let request = HostEffectRequest {
            effect_seq: 1,
            operation: "clock_now".to_owned(),
            receiver: None,
            arguments: vec![variant.clone()],
            result_capability: None,
            source_node_id: 0,
        };
        assert!(!request_arguments(&request)?.is_empty());
        let committed = HostReply::Committed(variant);
        let encoded = serde_json::to_vec(&committed).map_err(|_| ReplayError::CorruptedTape)?;
        let decoded: HostReply =
            serde_json::from_slice(&encoded).map_err(|_| ReplayError::CorruptedTape)?;
        assert_eq!(decoded, committed);
    }
    let failures = [
        HostReply::Failed(HostFailure {
            code: "noEncontrado".to_owned(),
            uncertain: false,
        }),
        HostReply::Uncertain(HostFailure {
            code: "tiempoAgotado".to_owned(),
            uncertain: true,
        }),
    ];
    for failure in failures {
        let encoded = serde_json::to_vec(&failure).map_err(|_| ReplayError::CorruptedTape)?;
        let decoded: HostReply =
            serde_json::from_slice(&encoded).map_err(|_| ReplayError::CorruptedTape)?;
        assert_eq!(decoded, failure);
    }
    Ok(())
}
