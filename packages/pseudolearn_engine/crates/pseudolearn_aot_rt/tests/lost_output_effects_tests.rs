use pseudolearn_aot_rt::*;
use std::cell::RefCell;
use std::io::{Cursor, ErrorKind, Write};
use std::rc::Rc;

#[derive(Clone, Default)]
struct Sink(Rc<RefCell<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct UnflushableSink;

impl Write for UnflushableSink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::from(ErrorKind::BrokenPipe))
    }
}

struct Ended {
    code: i32,
    errors: String,
    host_calls: u64,
    reproducible: bool,
}

fn site(start_line: u32) -> FaultSite {
    FaultSite {
        lexeme: String::new(),
        code: DiagnosticCode::DivisionByZero,
        range: SourceRange {
            source_id: 0,
            start_line,
            start_column: 1,
            end_line: start_line,
            end_column: 9,
        },
    }
}

fn metadata() -> ExecutableMetadata {
    ExecutableMetadata {
        settings: ExecutableSettings {
            source_name: "p.pseudo".to_owned(),
            locale: "en".to_owned(),
            forced_collection: false,
            limits: AotLimits::default(),
            boolean_words: BooleanWords {
                truth: "true".to_owned(),
                falsity: "false".to_owned(),
            },
            site_boolean_words: Vec::new(),
            error_template: "{path}:{line}:{column}: error: {message} [{code}]\n".to_owned(),
            warning_template: "{path}:{line}:{column}: warning: {message} [{code}]\n".to_owned(),
            information_template: "{path}:{line}:{column}: info: {message} [{code}]\n".to_owned(),
            exhausted_template: "{path}: input ended\n".to_owned(),
            source_names: Vec::new(),
        },
        sites: vec![site(2), site(7)],
        classes: Vec::new(),
    }
}

fn run(entry: EntryFunction, output: Box<dyn Write>) -> Ended {
    let errors = Sink::default();
    let (code, channel) = run_executable_with_effects(
        metadata(),
        entry,
        ProcessStreams {
            input: Box::new(Cursor::new(b"5\n".to_vec())),
            output,
            errors: Box::new(errors.clone()),
        },
        EffectChannel::standalone(),
    );
    let text = String::from_utf8_lossy(&errors.0.borrow()).into_owned();
    Ended {
        code,
        errors: text,
        host_calls: channel.host_observation().0,
        reproducible: channel.session().tape().is_reproducible(),
    }
}

fn set_aside_cell(context: *mut AotRuntimeContext) -> u64 {
    rt_aot_cell_local(context, 0, KIND_REFERENCE);
    entry_result(context).unwrap_or_default()
}

fn request_clock(context: *mut AotRuntimeContext) {
    let descriptor = effect_operation_index("request_clock").unwrap_or(u32::MAX);
    let cells = effect_operation_cells("request_clock").map_or(0, |(_, results)| results);
    let mut buffer = vec![0, 0, 0];
    buffer.extend((0..cells).map(|_| set_aside_cell(context)));
    rt_aot_effect_call(context, 1, descriptor, buffer.as_mut_ptr());
}

extern "C" fn write_then_request(context: *mut AotRuntimeContext) {
    rt_aot_write(context, 0, 1, KIND_INTEGER | NEWLINE_FLAG);
    request_clock(context);
}

extern "C" fn request_alone(context: *mut AotRuntimeContext) {
    request_clock(context);
}

extern "C" fn write_then_read(context: *mut AotRuntimeContext) {
    rt_aot_write(context, 0, 1, KIND_INTEGER | NEWLINE_FLAG);
    rt_aot_read(context, 1, KIND_INTEGER);
}

extern "C" fn divide(context: *mut AotRuntimeContext) {
    rt_aot_fault(context, 0);
}

fn assert_lost_at_the_write(ended: &Ended) {
    assert_eq!(ended.code, EXIT_FAILED);
    assert!(
        ended.errors.starts_with("p.pseudo:2:1: error: "),
        "{}",
        ended.errors
    );
    assert!(ended.errors.ends_with(" [executionResourcesExhausted]\n"));
    assert!(!ended.reproducible);
}

#[test]
fn a_lost_output_stops_the_program_before_its_next_effect() {
    let ended = run(write_then_request, Box::new(UnflushableSink));
    assert_lost_at_the_write(&ended);
    assert_eq!(ended.host_calls, 0);
}

#[test]
fn a_lost_output_stops_the_program_before_reading_its_input() {
    assert_lost_at_the_write(&run(write_then_read, Box::new(UnflushableSink)));
}

#[test]
fn an_accepted_output_lets_the_next_effect_happen() {
    let ended = run(write_then_request, Box::new(Sink::default()));
    assert_eq!((ended.code, ended.errors.as_str()), (EXIT_COMPLETED, ""));
    assert_eq!(ended.host_calls, 1);
    assert!(ended.reproducible);
}

#[test]
fn an_effect_without_previous_output_ignores_the_lost_stream() {
    let ended = run(request_alone, Box::new(UnflushableSink));
    assert_eq!((ended.code, ended.errors.as_str()), (EXIT_COMPLETED, ""));
}

#[test]
fn a_deterministic_fault_leaves_a_reproducible_tape() {
    let ended = run(divide, Box::new(Sink::default()));
    assert_eq!(ended.code, EXIT_FAILED);
    assert!(ended.reproducible);
}
