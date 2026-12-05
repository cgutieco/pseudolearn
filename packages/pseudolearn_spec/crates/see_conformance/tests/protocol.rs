mod adapter;
use see_conformance::protocol::{Session, SessionLimits, SessionRole};
use serde_json::json;
use std::process::Command;
use std::time::Duration;

const HELLO: &str = r#"{"kind":"hello","protocol":"see-protocol/1","subject":"fixture","subject_version":"1.0.0","capabilities":["execute"],"profiles":["es"]}"#;

fn scripted(body: &str) -> Command {
    let mut command = Command::new("sh");
    command.args([
        "-c",
        &format!("read line; printf '%s\\n' '{HELLO}'; {body}"),
    ]);
    command
}

fn limits(role: SessionRole, startup: Duration, request: Duration) -> SessionLimits {
    SessionLimits {
        role,
        startup,
        request,
    }
}

#[test]
fn negotiates_requests_and_retains_stderr() -> Result<(), String> {
    let adapter = adapter::Adapter::create()?;
    let mut session = Session::start(&mut adapter.command("normal"), Duration::from_secs(2))?;
    assert_eq!(
        session
            .hello
            .get("subject")
            .and_then(|value| value.as_str()),
        Some("fixture")
    );
    let response = session.request(&json!({"kind":"analyze","program":""}))?;
    assert_eq!(response.get("tree"), Some(&json!(true)));
    assert!(session.finish()?.contains("fixture stderr"));
    Ok(())
}

#[test]
fn rejects_malformed_incompatible_eof_and_hanging_adapters() -> Result<(), String> {
    let adapter = adapter::Adapter::create()?;
    for mode in ["malformed", "version", "eof", "timeout"] {
        let result = Session::start(&mut adapter.command(mode), Duration::from_millis(100));
        assert!(result.is_err(), "{mode} must fail negotiation");
    }
    Ok(())
}

#[test]
fn rejects_response_kind_mismatch() -> Result<(), String> {
    let adapter = adapter::Adapter::create()?;
    let mut session = Session::start(&mut adapter.command("wrong-kind"), Duration::from_secs(2))?;
    assert!(session.request(&json!({"kind":"analyze"})).is_err());
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_stalled_request_names_the_role_phase_limit_and_elapsed_time() -> Result<(), String> {
    let mut command = scripted("sleep 5");
    let mut session = Session::start_with_timeouts(
        &mut command,
        limits(
            SessionRole::Subject,
            Duration::from_secs(5),
            Duration::from_millis(50),
        ),
    )?;
    let failure = session
        .request(&json!({"kind":"execute","program":""}))
        .err()
        .unwrap_or_default();
    assert!(
        failure.starts_with("SEE-PROTOCOL: subject request timeout after "),
        "{failure}"
    );
    assert!(
        failure.contains("(limit 50 ms), kind execute; stderr: "),
        "{failure}"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_silent_oracle_fails_its_startup_with_its_own_role() {
    let mut command = Command::new("sh");
    command.args(["-c", "sleep 5"]);
    let failure = Session::start_with_timeouts(
        &mut command,
        limits(
            SessionRole::Oracle,
            Duration::from_millis(50),
            Duration::from_secs(5),
        ),
    )
    .err()
    .unwrap_or_default();
    assert!(
        failure.starts_with("SEE-PROTOCOL: oracle startup timeout after "),
        "{failure}"
    );
    assert!(failure.contains("(limit 50 ms), kind hello"), "{failure}");
}

#[cfg(unix)]
#[test]
fn an_adapter_that_closes_its_streams_is_reported_as_closed_not_timed_out() -> Result<(), String> {
    let mut command = scripted("exit 0");
    let mut session = Session::start_with_timeouts(
        &mut command,
        limits(
            SessionRole::Subject,
            Duration::from_secs(5),
            Duration::from_secs(5),
        ),
    )?;
    let failure = session
        .request(&json!({"kind":"execute","program":""}))
        .err()
        .unwrap_or_default();
    assert!(failure.contains("adapter closed its"), "{failure}");
    assert!(
        failure.contains("during request, kind execute"),
        "{failure}"
    );
    assert!(!failure.contains("timeout"), "{failure}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn stderr_beyond_one_mebibyte_is_drained_without_blocking_the_adapter() -> Result<(), String> {
    let mut command = scripted(
        "head -c 2097152 /dev/zero | tr '\\0' x >&2; read line; printf '%s\\n' '{\"kind\":\"shutdown\"}'",
    );
    let mut session = Session::start_with_timeouts(
        &mut command,
        limits(
            SessionRole::Subject,
            Duration::from_secs(10),
            Duration::from_secs(10),
        ),
    )?;
    let stderr = session.finish()?;
    assert_eq!(stderr.len(), 1_048_576);
    assert!(stderr.bytes().all(|byte| byte == b'x'));
    Ok(())
}
