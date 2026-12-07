use crate::error::CliError;
use crate::standard_streams::{deliver, end_protocol, report_failure};
use std::io::{ErrorKind, Write};

struct FailingSink(ErrorKind);

impl Write for FailingSink {
    fn write(&mut self, _bytes: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::from(self.0))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::from(self.0))
    }
}

#[test]
fn delivering_to_an_open_sink_writes_the_whole_text() -> std::io::Result<()> {
    let mut sink = Vec::new();
    deliver(&mut sink, "uno\ndos\n")?;
    assert_eq!(sink, b"uno\ndos\n");
    Ok(())
}

#[test]
fn delivering_to_a_closed_sink_reports_its_error_kind() {
    let outcome = deliver(&mut FailingSink(ErrorKind::BrokenPipe), "x");
    assert_eq!(
        outcome.err().map(|error| error.kind()),
        Some(ErrorKind::BrokenPipe)
    );
    let outcome = deliver(&mut FailingSink(ErrorKind::Other), "x");
    assert_eq!(
        outcome.err().map(|error| error.kind()),
        Some(ErrorKind::Other)
    );
}

#[test]
fn delivering_an_empty_text_still_flushes() {
    let mut sink = Vec::new();
    assert!(deliver(&mut sink, "").is_ok());
    assert_eq!(sink, Vec::<u8>::new());
    assert!(deliver(&mut FailingSink(ErrorKind::BrokenPipe), "").is_err());
}

#[test]
fn a_closed_reader_keeps_the_command_result() {
    let error = std::io::Error::from(ErrorKind::BrokenPipe);
    assert_eq!(report_failure(&error, "es"), Ok(()));
}

#[test]
fn any_other_write_failure_is_an_operational_error() {
    let error = std::io::Error::from(ErrorKind::Other);
    let failure = report_failure(&error, "en");
    assert_eq!(
        failure,
        Err(CliError::Operational("pseudo: cannot write -\n".to_owned()))
    );
    assert_eq!(failure.err().map(|error| error.exit_code()), Some(3));
}

#[test]
fn a_protocol_whose_peer_closed_the_stream_ends_with_code_one() {
    let error = std::io::Error::from(ErrorKind::BrokenPipe);
    assert_eq!(end_protocol(&error, "es"), Ok(1));
}

#[test]
fn a_protocol_that_cannot_write_for_another_reason_is_an_operational_error() {
    let error = std::io::Error::from(ErrorKind::Other);
    let failure = end_protocol(&error, "es");
    assert_eq!(failure.err().map(|error| error.exit_code()), Some(3));
}
