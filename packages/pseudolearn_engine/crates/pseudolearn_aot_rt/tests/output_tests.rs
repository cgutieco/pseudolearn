use pseudolearn_aot_rt::*;
use pseudolearn_diagnostics::DiagnosticCode;
use std::io::Cursor;

fn site(code: DiagnosticCode) -> FaultSite {
    FaultSite {
        lexeme: String::new(),
        code,
        range: SourceRange {
            source_id: 0,
            start_line: 3,
            start_column: 5,
            end_line: 3,
            end_column: 9,
        },
    }
}

fn config() -> AotConfig {
    AotConfig {
        limits: AotLimits::default(),
        seed: 7,
        boolean_words: BooleanWords {
            truth: "verdadero".to_owned(),
            falsity: "falso".to_owned(),
        },
    }
}

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

#[derive(Clone, Default)]
struct SharedSink(Rc<RefCell<Vec<u8>>>);

impl Write for SharedSink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct BrokenSink;

impl Write for BrokenSink {
    fn write(&mut self, _bytes: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("closed"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn session_writing_to(sink: Box<dyn Write>) -> AotSession {
    AotSession::new(
        config(),
        vec![site(DiagnosticCode::InternalFault)],
        AotStreams {
            input: Box::new(Cursor::new(Vec::new())),
            output: sink,
        },
    )
}

fn written(sink: &SharedSink) -> String {
    String::from_utf8_lossy(&sink.0.borrow()).into_owned()
}

#[test]
fn values_are_written_in_call_order_with_optional_newlines() {
    let sink = SharedSink::default();
    let mut session = session_writing_to(Box::new(sink.clone()));
    let pointer = session.context_pointer();
    assert_eq!(rt_aot_write(pointer, 0, 7, KIND_INTEGER), STATUS_CONTINUE);
    assert_eq!(rt_aot_write(pointer, 0, 1, KIND_BOOLEAN), STATUS_CONTINUE);
    assert_eq!(
        rt_aot_write(pointer, 0, 2.5_f64.to_bits(), KIND_REAL | NEWLINE_FLAG),
        STATUS_CONTINUE
    );
    assert_eq!(written(&sink), "7verdadero2.5\n");
}

#[test]
fn writing_a_non_finite_real_fails_without_output() {
    let sink = SharedSink::default();
    let mut session = session_writing_to(Box::new(sink.clone()));
    let status = rt_aot_write(
        session.context_pointer(),
        0,
        f64::INFINITY.to_bits(),
        KIND_REAL,
    );
    assert_eq!(status, STATUS_FAILED);
    assert_eq!(written(&sink), "");
}

#[test]
fn an_unknown_kind_is_an_internal_fault() {
    let mut session = session_writing_to(Box::new(SharedSink::default()));
    assert_eq!(
        rt_aot_write(session.context_pointer(), 0, 1, 42),
        STATUS_FAILED
    );
    let code = session.engine().fault().and_then(|record| record.code);
    assert_eq!(code, Some(DiagnosticCode::InternalFault));
}

#[test]
fn a_closed_output_stream_exhausts_the_execution_resources() {
    let mut session = session_writing_to(Box::new(BrokenSink));
    assert_eq!(
        rt_aot_write(session.context_pointer(), 0, 1, KIND_INTEGER),
        STATUS_FAILED
    );
    let code = session.engine().fault().and_then(|record| record.code);
    assert_eq!(code, Some(DiagnosticCode::ExecutionResourcesExhausted));
}

#[test]
fn flush_reaches_the_underlying_stream() {
    let mut session = session_writing_to(Box::new(SharedSink::default()));
    assert!(session.engine_mut().flush_output().is_ok());
}

fn sample_metadata() -> ExecutableMetadata {
    ExecutableMetadata {
        settings: ExecutableSettings {
            source_name: "test.pseudo".to_owned(),
            locale: "es".to_owned(),
            forced_collection: false,
            limits: AotLimits::default(),
            boolean_words: BooleanWords {
                truth: "verdadero".to_owned(),
                falsity: "falso".to_owned(),
            },
            site_boolean_words: Vec::new(),
            error_template: String::new(),
            warning_template: String::new(),
            information_template: String::new(),
            exhausted_template: String::new(),
            source_names: Vec::new(),
        },
        sites: vec![site(DiagnosticCode::InternalFault)],
        classes: Vec::new(),
    }
}

extern "C" fn write_concatenated(context: *mut AotRuntimeContext) {
    let text = b"a";
    if rt_aot_text_literal(context, 0, text.as_ptr(), text.len()) != STATUS_CONTINUE {
        return;
    }
    let handle = rt_aot_write(context, 0, 1, KIND_INTEGER);
    if handle != STATUS_CONTINUE {
        return;
    }
    let _ = rt_aot_write(context, 0, 1, KIND_BOOLEAN | STATEMENT_END_FLAG);
}

extern "C" fn write_empty_text(context: *mut AotRuntimeContext) {
    let _ = rt_aot_text_literal(context, 0, std::ptr::null(), 0);
    let _ = rt_aot_write(context, 0, 0, KIND_INTEGER | STATEMENT_END_FLAG);
}

extern "C" fn write_single_one(context: *mut AotRuntimeContext) {
    let _ = rt_aot_write(context, 0, 1, KIND_INTEGER | STATEMENT_END_FLAG);
}

extern "C" fn write_single_two(context: *mut AotRuntimeContext) {
    let _ = rt_aot_write(context, 0, 2, KIND_INTEGER | STATEMENT_END_FLAG);
}

#[test]
fn statement_end_records_single_concatenated_console_entry() -> Result<(), String> {
    let sink = SharedSink::default();
    let (code, channel) = run_executable_with_effects(
        sample_metadata(),
        write_concatenated,
        ProcessStreams {
            input: Box::new(Cursor::new(Vec::new())),
            output: Box::new(sink.clone()),
            errors: Box::new(Vec::new()),
        },
        EffectChannel::standalone(),
    );
    assert_eq!(code, EXIT_COMPLETED);
    assert_eq!(written(&sink), "1verdadero");
    let entries = channel.session().tape().entries();
    assert_eq!(entries.len(), 1);
    let recorded = entries.first().ok_or("missing console entry")?;
    assert_eq!(recorded.capability_kind, "console");
    assert_eq!(recorded.operation, "write");
    assert_eq!(recorded.payload_bytes, b"1verdadero");
    Ok(())
}

#[test]
fn writing_zero_records_single_console_entry() -> Result<(), String> {
    let sink = SharedSink::default();
    let (code, channel) = run_executable_with_effects(
        sample_metadata(),
        write_empty_text,
        ProcessStreams {
            input: Box::new(Cursor::new(Vec::new())),
            output: Box::new(sink.clone()),
            errors: Box::new(Vec::new()),
        },
        EffectChannel::standalone(),
    );
    assert_eq!(code, EXIT_COMPLETED);
    assert_eq!(written(&sink), "0");
    assert_eq!(channel.session().tape().entries().len(), 1);
    Ok(())
}

#[test]
fn replay_detects_mismatched_console_output_as_divergence() -> Result<(), String> {
    let (code, recorded) = run_executable_with_effects(
        sample_metadata(),
        write_single_one,
        ProcessStreams {
            input: Box::new(Cursor::new(Vec::new())),
            output: Box::new(SharedSink::default()),
            errors: Box::new(Vec::new()),
        },
        EffectChannel::standalone(),
    );
    assert_eq!(code, EXIT_COMPLETED);
    let tape = recorded.session().tape().clone();
    let identity = tape.identity.clone();
    let replay_session = pseudolearn_runtime::EffectSession::from_tape(tape, &identity)
        .map_err(|error| format!("{error:?}"))?;
    let (replay_code, replayer) = run_executable_with_effects(
        sample_metadata(),
        write_single_two,
        ProcessStreams {
            input: Box::new(Cursor::new(Vec::new())),
            output: Box::new(SharedSink::default()),
            errors: Box::new(Vec::new()),
        },
        EffectChannel::new(replay_session, AotHostProvider::new()),
    );
    assert_eq!(replay_code, EXIT_REPLAY);
    assert_eq!(
        replayer.failure(),
        Some(&pseudolearn_runtime::ReplayError::Divergence)
    );
    Ok(())
}
