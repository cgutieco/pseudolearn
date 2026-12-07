use crate::error::CliError;
use crate::options::CliOptions;
use crate::project_report::{Stream, has_failures, render};
use crate::project_session::{call, prepare};
use crate::standard_streams::write_report;
use serde_json::Value;

pub fn execute_check(options: &CliOptions) -> Result<i32, CliError> {
    let prepared = prepare(options, false)?;
    let outcome = call("analyze_project", &prepared.arguments)?;
    if options.json_output {
        write_report(&options.interface_language, &format!("{outcome}\n"))?;
    } else {
        render(options, &prepared.snapshot, (&outcome, Stream::Standard))?;
    }
    Ok(i32::from(has_failures(&outcome)))
}

pub fn execute_run(options: &CliOptions) -> Result<i32, CliError> {
    let mut prepared = prepare(options, true)?;
    crate::project_execution::configure(options, &mut prepared.arguments)?;
    let outcome = crate::project_execution::run(options, &prepared.arguments)?;
    let locale = &options.interface_language;
    if options.json_output {
        write_report(locale, &format!("{outcome}\n"))?;
    } else {
        let output = outcome.get("output").and_then(Value::as_str).unwrap_or("");
        let label = &prepared.snapshot.label;
        if let Some(code) = crate::program_output::present_output(locale, label, output) {
            return Ok(code);
        }
        render(options, &prepared.snapshot, (&outcome, Stream::Error))?;
    }
    Ok(i32::from(!completed(&outcome)))
}

fn completed(outcome: &Value) -> bool {
    outcome.pointer("/termination/kind").and_then(Value::as_str) == Some("completed")
}
