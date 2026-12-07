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

fn metadata(code: &str) -> Result<ExecutableMetadata, String> {
    let code = DiagnosticCode::from_name(code).ok_or_else(|| format!("unknown code {code}"))?;
    Ok(ExecutableMetadata {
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
        sites: vec![FaultSite {
            lexeme: String::new(),
            code,
            range: SourceRange {
                source_id: 0,
                start_line: 2,
                start_column: 1,
                end_line: 2,
                end_column: 9,
            },
        }],
        classes: Vec::new(),
    })
}

fn run(
    metadata: ExecutableMetadata,
    entry: EntryFunction,
    output: Box<dyn Write>,
) -> (i32, String) {
    let errors = Sink::default();
    let code = run_executable(
        metadata,
        entry,
        ProcessStreams {
            input: Box::new(Cursor::new(Vec::new())),
            output,
            errors: Box::new(errors.clone()),
        },
    );
    let text = String::from_utf8_lossy(&errors.0.borrow()).into_owned();
    (code, text)
}

extern "C" fn write_one(context: *mut AotRuntimeContext) {
    rt_aot_write(context, 0, 1, KIND_INTEGER | NEWLINE_FLAG);
}

extern "C" fn write_then_fault(context: *mut AotRuntimeContext) {
    rt_aot_write(context, 0, 1, KIND_INTEGER | NEWLINE_FLAG);
    rt_aot_fault(context, 0);
}

extern "C" fn write_nothing(_context: *mut AotRuntimeContext) {}

#[test]
fn a_flushable_output_completes_the_program() -> Result<(), String> {
    let (code, errors) = run(
        metadata("divisionByZero")?,
        write_one,
        Box::new(Sink::default()),
    );
    assert_eq!(code, EXIT_COMPLETED);
    assert_eq!(errors, "");
    Ok(())
}

#[test]
fn an_unflushable_output_exhausts_the_resources_at_the_last_write() -> Result<(), String> {
    let (code, errors) = run(
        metadata("divisionByZero")?,
        write_one,
        Box::new(UnflushableSink),
    );
    assert_eq!(code, EXIT_FAILED);
    assert!(errors.starts_with("p.pseudo:2:1: error: "));
    assert!(errors.ends_with(" [executionResourcesExhausted]\n"));
    Ok(())
}

#[test]
fn an_earlier_program_fault_survives_an_unflushable_output() -> Result<(), String> {
    let (code, errors) = run(
        metadata("divisionByZero")?,
        write_then_fault,
        Box::new(UnflushableSink),
    );
    assert_eq!(code, EXIT_FAILED);
    assert!(errors.ends_with(" [divisionByZero]\n"));
    assert!(!errors.contains("executionResourcesExhausted"));
    Ok(())
}

#[test]
fn a_program_without_output_ignores_an_unflushable_output() -> Result<(), String> {
    let (code, errors) = run(
        metadata("divisionByZero")?,
        write_nothing,
        Box::new(UnflushableSink),
    );
    assert_eq!(code, EXIT_COMPLETED);
    assert_eq!(errors, "");
    Ok(())
}
