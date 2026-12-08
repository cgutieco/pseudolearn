use crate::messages;
use crate::options::CliOptions;
use crate::output_streams::{error_ranges, pending_error_ranges, segments};
use crate::standard_streams::{write_error, write_program_output};
use pseudolearn_api::{ApiDiagnostic, ApiPosition, ApiSpan};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Presented {
    Shown,
    Lost,
}

fn present_batch(
    options: &CliOptions,
    source: (&str, &str),
    response: &Value,
    printed: &mut usize,
) -> Presented {
    if options.json_output {
        return Presented::Shown;
    }
    let output = response.get("output").and_then(Value::as_str).unwrap_or("");
    let errors = error_ranges(response);
    for (stream, text) in segments(output, *printed, pending_error_ranges(&errors, *printed)) {
        if write_program_output(stream, text).is_err() {
            return Presented::Lost;
        }
    }
    *printed = output.len();
    if options.execution.trace {
        let events = response
            .get("events")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        crate::trace_output::render(source.0, source.1, &options.interface_language, events);
    }
    Presented::Shown
}

pub(crate) fn show_batch(
    options: &CliOptions,
    source: (&str, &str),
    response: &Value,
    printed: &mut usize,
) -> Option<i32> {
    match present_batch(options, source, response, printed) {
        Presented::Shown => None,
        Presented::Lost => Some(report_lost_output(&options.interface_language, source.0)),
    }
}

pub(crate) fn present_output(locale: &str, path: &str, output: &str) -> Option<i32> {
    match write_program_output(crate::output_streams::Stream::Output, output) {
        Ok(()) => None,
        Err(_) => Some(report_lost_output(locale, path)),
    }
}

pub(crate) fn report_lost_output(locale: &str, path: &str) -> i32 {
    write_error(&lost_output_line(locale, path));
    1
}

pub(crate) fn lost_output_line(locale: &str, path: &str) -> String {
    let origin = ApiPosition { line: 1, column: 1 };
    let diagnostic = ApiDiagnostic {
        code: "executionResourcesExhausted".to_owned(),
        class: "runtime".to_owned(),
        severity: "error".to_owned(),
        message: String::new(),
        span: ApiSpan::new(origin.clone(), origin),
        arguments: BTreeMap::new(),
        related: Vec::new(),
    };
    let message = pseudolearn_api::render_diagnostic(&diagnostic, locale);
    messages::render(
        "diagnosticErrorWithoutPosition",
        locale,
        &[
            ("path", path),
            ("message", &message),
            ("code", &diagnostic.code),
        ],
    )
}
