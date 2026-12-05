use crate::protocol_streams::{WriteRequest, read_errors, read_responses, write_requests};
use serde_json::Value;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionRole {
    Subject,
    Oracle,
}

#[derive(Clone, Copy, Debug)]
pub struct SessionLimits {
    pub role: SessionRole,
    pub startup: Duration,
    pub request: Duration,
}

#[derive(Clone, Copy)]
enum SessionPhase {
    Startup,
    Request,
}

enum Interruption {
    Timeout,
    OutputClosed,
    InputClosed(String),
}

impl From<RecvTimeoutError> for Interruption {
    fn from(error: RecvTimeoutError) -> Self {
        match error {
            RecvTimeoutError::Timeout => Self::Timeout,
            RecvTimeoutError::Disconnected => Self::OutputClosed,
        }
    }
}

struct PendingExchange {
    phase: SessionPhase,
    kind: String,
    limit: Duration,
    started: Instant,
}

pub struct Session {
    child: Child,
    writer: Sender<WriteRequest>,
    responses: Receiver<Result<String, String>>,
    errors: Receiver<String>,
    pub hello: Value,
    limits: SessionLimits,
}

impl Session {
    pub fn start(command: &mut Command, timeout: Duration) -> Result<Self, String> {
        Self::start_with_timeouts(
            command,
            SessionLimits {
                role: SessionRole::Subject,
                startup: timeout,
                request: timeout,
            },
        )
    }

    pub fn start_with_timeouts(
        command: &mut Command,
        limits: SessionLimits,
    ) -> Result<Self, String> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                format!(
                    "SEE-PROTOCOL: {} adapter did not start: {error}",
                    role_name(limits.role)
                )
            })?;
        let input = child.stdin.take().ok_or("Missing adapter stdin")?;
        let output = child.stdout.take().ok_or("Missing adapter stdout")?;
        let stderr = child.stderr.take().ok_or("Missing adapter stderr")?;
        let mut session = Self {
            child,
            writer: write_requests(input),
            responses: read_responses(output),
            errors: read_errors(stderr),
            hello: Value::Null,
            limits,
        };
        session.hello = session.exchange(
            &serde_json::json!({"kind":"hello","protocol":"see-protocol/1"}),
            SessionPhase::Startup,
        )?;
        validate_hello(&session.hello)?;
        Ok(session)
    }

    pub fn request(&mut self, request: &Value) -> Result<Value, String> {
        self.exchange(request, SessionPhase::Request)
    }

    fn exchange(&mut self, request: &Value, phase: SessionPhase) -> Result<Value, String> {
        let bytes = serde_json::to_vec(request).map_err(|error| error.to_string())?;
        if bytes.len() > 1_048_576 {
            return Err("SEE-PROTOCOL: oversized request".to_owned());
        }
        let pending = PendingExchange {
            phase,
            kind: request
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_owned(),
            limit: match phase {
                SessionPhase::Startup => self.limits.startup,
                SessionPhase::Request => self.limits.request,
            },
            started: Instant::now(),
        };
        self.send(bytes, &pending)?;
        let line = self
            .responses
            .recv_timeout(remaining(&pending))
            .map_err(|error| self.failure(&pending, error.into()))??;
        let response: Value = serde_json::from_str(&line)
            .map_err(|error| format!("SEE-PROTOCOL: malformed JSON: {error}"))?;
        if response.get("kind") != request.get("kind") {
            return Err("SEE-PROTOCOL: response kind mismatch".to_owned());
        }
        if response.get("error").is_some() {
            return Err(format!("SEE-PROTOCOL: adapter error {response}"));
        }
        Ok(response)
    }

    fn send(&self, bytes: Vec<u8>, pending: &PendingExchange) -> Result<(), String> {
        let (sender, completion) = channel();
        self.writer
            .send(WriteRequest {
                bytes,
                completion: sender,
            })
            .map_err(|_| self.failure(pending, writer_stopped()))?;
        completion
            .recv_timeout(pending.limit)
            .map_err(|error| match error {
                RecvTimeoutError::Timeout => self.failure(pending, Interruption::Timeout),
                RecvTimeoutError::Disconnected => self.failure(pending, writer_stopped()),
            })?
            .map_err(|error| self.failure(pending, Interruption::InputClosed(error)))
    }

    fn failure(&self, pending: &PendingExchange, interruption: Interruption) -> String {
        let role = role_name(self.limits.role);
        let phase = phase_name(pending.phase);
        let stderr = self
            .errors
            .recv_timeout(Duration::from_millis(100))
            .unwrap_or_default();
        match interruption {
            Interruption::Timeout => format!(
                "SEE-PROTOCOL: {role} {phase} timeout after {} ms (limit {}), kind {}; stderr: {stderr}",
                pending.started.elapsed().as_millis(),
                limit_text(pending.limit),
                pending.kind
            ),
            Interruption::OutputClosed => format!(
                "SEE-PROTOCOL: {role} adapter closed its output during {phase}, kind {}; stderr: {stderr}",
                pending.kind
            ),
            Interruption::InputClosed(cause) => format!(
                "SEE-PROTOCOL: {role} adapter closed its input during {phase}, kind {}: {cause}; stderr: {stderr}",
                pending.kind
            ),
        }
    }

    pub fn finish(&mut self) -> Result<String, String> {
        self.request(&serde_json::json!({"kind":"shutdown"}))?;
        let role = role_name(self.limits.role);
        let deadline = Instant::now()
            .checked_add(self.limits.request)
            .ok_or("SEE-PROTOCOL: time overflow")?;
        while self
            .child
            .try_wait()
            .map_err(|error| error.to_string())?
            .is_none()
        {
            if Instant::now() >= deadline {
                return Err(format!(
                    "SEE-PROTOCOL: {role} shutdown timeout (limit {})",
                    limit_text(self.limits.request)
                ));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if self
            .child
            .try_wait()
            .map_err(|error| error.to_string())?
            .is_some_and(|status| !status.success())
        {
            return Err(format!(
                "SEE-PROTOCOL: {role} adapter exited unsuccessfully during shutdown"
            ));
        }
        self.errors
            .recv_timeout(self.limits.request)
            .map_err(|error| {
                format!("SEE-PROTOCOL: {role} stderr not collected during shutdown: {error}")
            })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _killed = self.child.kill();
        let _waited = self.child.wait();
    }
}

fn writer_stopped() -> Interruption {
    Interruption::InputClosed("input writer stopped".to_owned())
}

fn remaining(pending: &PendingExchange) -> Duration {
    pending.limit.saturating_sub(pending.started.elapsed())
}

fn role_name(role: SessionRole) -> &'static str {
    match role {
        SessionRole::Subject => "subject",
        SessionRole::Oracle => "oracle",
    }
}

fn phase_name(phase: SessionPhase) -> &'static str {
    match phase {
        SessionPhase::Startup => "startup",
        SessionPhase::Request => "request",
    }
}

fn limit_text(limit: Duration) -> String {
    if limit.subsec_nanos() == 0 {
        format!("{} s", limit.as_secs())
    } else {
        format!("{} ms", limit.as_millis())
    }
}

fn validate_hello(hello: &Value) -> Result<(), String> {
    if hello.get("protocol").and_then(Value::as_str) != Some("see-protocol/1") {
        return Err("SEE-PROTOCOL: incompatible version".to_owned());
    }
    for name in ["subject", "subject_version"] {
        if !hello
            .get(name)
            .and_then(Value::as_str)
            .is_some_and(|value| !value.is_empty())
        {
            return Err(format!("SEE-PROTOCOL: missing {name}"));
        }
    }
    for name in ["capabilities", "profiles"] {
        if !hello
            .get(name)
            .and_then(Value::as_array)
            .is_some_and(|values| values.iter().all(Value::is_string))
        {
            return Err(format!("SEE-PROTOCOL: missing {name}"));
        }
    }
    Ok(())
}
