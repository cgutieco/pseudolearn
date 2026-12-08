use crate::dap_effects::EffectHost;
use crate::error::CliError;
use crate::options::CliOptions;
use crate::output_streams::{pending_error_ranges, segments};
use crate::program_output::report_lost_output;
use crate::run_command::{render_diagnostics, render_rejected};
use crate::standard_streams::{write_error, write_program_output};
use crate::{messages, physical_session, tape_files};
use pseudolearn_api::{ConsoleExecution, ConsoleTermination, ExecuteRequest};
use serde_json::Value;
use std::io::BufRead;

pub(crate) fn execute(
    options: &CliOptions,
    path: &str,
    request: &ExecuteRequest,
) -> Result<i32, CliError> {
    let mut execution = match ConsoleExecution::start(request) {
        Ok(execution) => execution,
        Err(error) if options.execution.replay_tape.is_some() => {
            return Err(CliError::Operational(error.to_string()));
        }
        Err(_) => return render_rejected(options, path, request),
    };
    let mut host = physical_session::open_host(&options.execution)?
        .map(EffectHost::new)
        .transpose()
        .map_err(CliError::Operational)?;
    drive_console(&mut execution, host.as_mut(), options, path)
}

fn drive_console(
    execution: &mut ConsoleExecution,
    mut host: Option<&mut EffectHost>,
    options: &CliOptions,
    path: &str,
) -> Result<i32, CliError> {
    let mut printed = 0usize;
    loop {
        let step = execution.advance(4096).map_err(operational)?;
        for (stream, text) in segments(
            step.output,
            printed,
            pending_error_ranges(step.error_ranges, printed),
        ) {
            if write_program_output(stream, text).is_err() {
                return Ok(report_lost_output(&options.interface_language, path));
            }
        }
        printed = step.output.len();
        match step.termination {
            ConsoleTermination::Running => {}
            ConsoleTermination::AwaitingEffects(effects) => {
                let Some(physical) = host.as_deref_mut() else {
                    return finish_console(execution, options, path, (false, 1));
                };
                resolve_effects(execution, effects, physical)?;
            }
            ConsoleTermination::AwaitingInput => {
                if !feed_input(execution)? {
                    return Ok(exhaust_input(execution, options, path));
                }
            }
            ConsoleTermination::Ended {
                completed,
                exit_code,
            } => return finish_console(execution, options, path, (completed, exit_code)),
        }
    }
}

fn resolve_effects(
    execution: &mut ConsoleExecution,
    effects: Vec<Value>,
    host: &mut EffectHost,
) -> Result<(), CliError> {
    let mut submitted = false;
    for effect in effects {
        submitted |= host.submit(effect).map_err(CliError::Operational)?;
    }
    let completed = host.wait_completed();
    if (submitted || host.is_pending()) && completed.is_empty() {
        return Err(CliError::Operational("host worker closed".to_owned()));
    }
    for (request, reply) in completed {
        let sequence = request
            .get("effect_seq")
            .and_then(Value::as_u64)
            .ok_or_else(|| CliError::Operational("missing effect sequence".to_owned()))?;
        execution
            .deliver_effect(sequence, reply)
            .map_err(operational)?;
    }
    Ok(())
}

fn feed_input(execution: &mut ConsoleExecution) -> Result<bool, CliError> {
    let mut input = String::new();
    let count = std::io::stdin()
        .lock()
        .read_line(&mut input)
        .map_err(operational)?;
    if count == 0 {
        return Ok(false);
    }
    execution
        .supply_input(input.trim_end_matches(['\r', '\n']))
        .map_err(operational)?;
    Ok(true)
}

fn exhaust_input(execution: &ConsoleExecution, options: &CliOptions, path: &str) -> i32 {
    write_error(&messages::render(
        "inputExhausted",
        &options.interface_language,
        &[("path", path)],
    ));
    render_diagnostics(options, path, &execution.diagnostics());
    1
}

fn finish_console(
    execution: &ConsoleExecution,
    options: &CliOptions,
    path: &str,
    (completed, exit_code): (bool, u8),
) -> Result<i32, CliError> {
    if let Some(target) = &options.execution.record_tape {
        let bytes = execution.tape_bytes().map_err(operational)?;
        tape_files::persist_bytes(target, &bytes)?;
    }
    render_diagnostics(options, path, &execution.diagnostics());
    Ok(if completed { i32::from(exit_code) } else { 1 })
}

fn operational(error: impl std::fmt::Display) -> CliError {
    CliError::Operational(error.to_string())
}
