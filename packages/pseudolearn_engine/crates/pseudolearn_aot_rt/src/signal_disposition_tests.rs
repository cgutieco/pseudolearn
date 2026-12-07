use crate::signal_disposition::ignore_broken_pipe_before_threads_start;
use std::io::{ErrorKind, Write};

#[test]
fn ignoring_the_broken_pipe_signal_twice_is_idempotent() {
    ignore_broken_pipe_before_threads_start();
    ignore_broken_pipe_before_threads_start();
}

#[test]
fn a_pipe_without_reader_reports_a_broken_pipe_error() -> std::io::Result<()> {
    ignore_broken_pipe_before_threads_start();
    let (reader, mut writer) = std::io::pipe()?;
    drop(reader);
    let outcome = writer.write_all(b"lost");
    assert_eq!(
        outcome.err().map(|error| error.kind()),
        Some(ErrorKind::BrokenPipe)
    );
    Ok(())
}

#[test]
fn an_empty_write_to_a_pipe_without_reader_does_not_signal() -> std::io::Result<()> {
    ignore_broken_pipe_before_threads_start();
    let (reader, mut writer) = std::io::pipe()?;
    drop(reader);
    assert!(writer.write_all(b"").is_ok());
    Ok(())
}
