use crate::error::CliError;
use crate::messages;
use crate::output_streams::Stream;
use std::io::{ErrorKind, Write};

const DISCONNECTED: i32 = 1;

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct OutputLost;

pub(crate) fn deliver(sink: &mut impl Write, text: &str) -> std::io::Result<()> {
    sink.write_all(text.as_bytes())?;
    sink.flush()
}

pub(crate) fn write_program_output(stream: Stream, text: &str) -> Result<(), OutputLost> {
    let delivered = match stream {
        Stream::Output => deliver(&mut std::io::stdout().lock(), text),
        Stream::Error => deliver(&mut std::io::stderr().lock(), text),
    };
    delivered.map_err(|_| OutputLost)
}

pub(crate) fn write_report(locale: &str, text: &str) -> Result<(), CliError> {
    deliver(&mut std::io::stdout().lock(), text).or_else(|error| report_failure(&error, locale))
}

pub(crate) fn report_failure(error: &std::io::Error, locale: &str) -> Result<(), CliError> {
    if error.kind() == ErrorKind::BrokenPipe {
        return Ok(());
    }
    Err(CliError::Operational(messages::render(
        "unwritableOutput",
        locale,
        &[("path", "-")],
    )))
}

pub(crate) fn end_protocol(error: &std::io::Error, locale: &str) -> Result<i32, CliError> {
    report_failure(error, locale).map(|()| DISCONNECTED)
}

pub(crate) fn write_error(text: &str) {
    let _discarded = deliver(&mut std::io::stderr().lock(), text);
}
