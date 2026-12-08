use crate::standard_streams::{write_error, write_report};
use crate::{error::CliError, messages, options::CliOptions};
use pseudolearn_api::{ApiDiagnostic, ApiSession, ExecuteRequest, detect_vocabulary_profile};
use serde_json::{Value, json};
use std::io::BufRead;

pub fn execute_run(options: &CliOptions) -> Result<i32, CliError> {
    let locale = &options.interface_language;
    let path = options
        .positional_arguments
        .first()
        .ok_or_else(|| CliError::Usage(messages::missing_input(locale).to_owned()))?;
    let source = std::fs::read_to_string(path)
        .map_err(|_| CliError::Operational(messages::unreadable_input(locale, path)))?;
    let request = build_request(options, source)?;
    if options.execution.native {
        return crate::native_run_command::execute_native(options, path, request);
    }
    if !options.json_output && !options.execution.trace && !options.execution.editor {
        return crate::console_run::execute(options, path, &request);
    }
    let mut session = ApiSession::default();
    crate::physical_session::declare_network_capabilities(&mut session)?;
    let analysis = result(session.call("create_analysis", &json!(request)))?;
    let mut start = serde_json::to_value(&request).map_err(operational)?;
    if let Some(fields) = start.as_object_mut() {
        fields.insert(
            "analysis".to_owned(),
            analysis.get("resource").cloned().unwrap_or(Value::Null),
        );
    }
    let resource = match result(session.call("start", &start)) {
        Ok(execution) => execution.get("resource").cloned().unwrap_or(Value::Null),
        Err(error) if options.execution.replay_tape.is_some() => return Err(error),
        Err(_) => return render_rejected(options, path, &request),
    };
    let mut host = crate::physical_session::open_host(&options.execution)?
        .map(crate::dap_effects::EffectHost::new)
        .transpose()
        .map_err(CliError::Operational)?;
    stream_execution(
        (&mut session, &resource, host.as_mut()),
        options,
        (path, &request.program),
    )
}

fn stream_execution(
    (session, resource, mut host): (
        &mut ApiSession,
        &Value,
        Option<&mut crate::dap_effects::EffectHost>,
    ),
    options: &CliOptions,
    source: (&str, &str),
) -> Result<i32, CliError> {
    let mut output_bytes = 0;
    let mut window = crate::tape_window::TapeWindow::new();
    loop {
        let mut response = advance_with_window(session, resource, &mut window)?;
        if let Some(code) =
            crate::program_output::show_batch(options, source, &response, &mut output_bytes)
        {
            return Ok(code);
        }
        if let Some(code) = finish_stream_step(
            (session, resource, host.as_deref_mut()),
            (&mut response, &mut window),
            options,
            source.0,
        )? {
            return Ok(code);
        }
    }
}

fn finish_stream_step(
    (session, resource, host): (
        &mut ApiSession,
        &Value,
        Option<&mut crate::dap_effects::EffectHost>,
    ),
    (response, window): (&mut Value, &mut crate::tape_window::TapeWindow),
    options: &CliOptions,
    path: &str,
) -> Result<Option<i32>, CliError> {
    match response
        .pointer("/termination/kind")
        .and_then(Value::as_str)
    {
        Some("running") => Ok(None),
        Some("awaiting_effect") if host.is_some() => {
            if let Some(physical) = host {
                crate::physical_session::resolve_effect(session, resource, response, physical)?;
            }
            Ok(None)
        }
        Some("awaiting_input") if feed_input(session, resource, response)? => Ok(None),
        Some("awaiting_input") => {
            window.splice(response);
            finish(options, path, response).map(Some)
        }
        _ => {
            window.splice(response);
            conclude(options, path, response).map(Some)
        }
    }
}

fn advance_with_window(
    session: &mut ApiSession,
    resource: &Value,
    window: &mut crate::tape_window::TapeWindow,
) -> Result<Value, CliError> {
    let mut response = result(session.call(
        "advance",
        &json!({"resource":resource,"batch_size":4096,"effect_tape_from":window.request_start()}),
    ))?;
    window.absorb(&mut response)?;
    Ok(response)
}

fn conclude(options: &CliOptions, path: &str, response: &Value) -> Result<i32, CliError> {
    if let Some(target) = &options.execution.record_tape {
        crate::tape_files::persist(target, response)?;
    }
    finish(options, path, response)
}

pub(crate) fn feed_input(
    session: &mut ApiSession,
    resource: &Value,
    response: &Value,
) -> Result<bool, CliError> {
    let mut input = String::new();
    let count = std::io::stdin()
        .lock()
        .read_line(&mut input)
        .map_err(operational)?;
    if count == 0 {
        return Ok(false);
    }
    let mut request = response.get("pending_input").cloned().unwrap_or(json!({}));
    request["resource"] = resource.clone();
    request["text"] = json!(input.trim_end_matches(['\r', '\n']));
    result(session.call("input", &request))?;
    Ok(true)
}

fn finish(options: &CliOptions, path: &str, response: &Value) -> Result<i32, CliError> {
    if options.json_output {
        write_report(&options.interface_language, &format!("{response}\n"))?;
    } else {
        if response
            .pointer("/termination/kind")
            .and_then(Value::as_str)
            == Some("awaiting_input")
        {
            write_error(&messages::render(
                "inputExhausted",
                &options.interface_language,
                &[("path", path)],
            ));
        }
        let diagnostics: Vec<ApiDiagnostic> =
            serde_json::from_value(response.get("diagnostics").cloned().unwrap_or(json!([])))
                .map_err(operational)?;
        render_diagnostics(options, path, &diagnostics);
    }
    Ok(process_exit_code(response))
}

fn process_exit_code(response: &Value) -> i32 {
    let completed = response
        .pointer("/termination/kind")
        .and_then(Value::as_str)
        == Some("completed");
    if !completed {
        return 1;
    }
    response
        .get("exit_code")
        .and_then(Value::as_u64)
        .and_then(|code| i32::try_from(code).ok())
        .unwrap_or(0)
}

pub(crate) fn render_rejected(
    options: &CliOptions,
    path: &str,
    request: &ExecuteRequest,
) -> Result<i32, CliError> {
    let response = pseudolearn_api::execute_program(request);
    if options.json_output {
        let document = serde_json::to_string(&response).map_err(operational)?;
        write_report(&options.interface_language, &format!("{document}\n"))?;
    } else {
        render_diagnostics(options, path, &response.diagnostics);
    }
    Ok(1)
}

pub(crate) fn render_diagnostics(options: &CliOptions, path: &str, diagnostics: &[ApiDiagnostic]) {
    let source = std::fs::read_to_string(path).ok();
    for diagnostic in diagnostics {
        write_error(&messages::format_diagnostic_report(
            &options.interface_language,
            path,
            source.as_deref(),
            diagnostic,
        ));
    }
}

fn result(response: Value) -> Result<Value, CliError> {
    if let Value::Object(mut fields) = response {
        if let Some(value) = fields.remove("value") {
            return Ok(value);
        }
        return Err(operational(Value::Object(fields)));
    }
    Err(operational(response))
}

fn operational(error: impl std::fmt::Display) -> CliError {
    CliError::Operational(error.to_string())
}

pub(crate) fn build_request(
    options: &CliOptions,
    source: String,
) -> Result<ExecuteRequest, CliError> {
    let profile = options.vocabulary.clone().unwrap_or_else(|| {
        detect_vocabulary_profile(&source)
            .unwrap_or("es")
            .to_owned()
    });
    let execution_mode = if options.execution.replay_tape.is_some() {
        Some("replay_from_tape".to_owned())
    } else {
        None
    };
    let effect_tape = if let Some(path) = &options.execution.replay_tape {
        Some(crate::tape_files::read(path)?)
    } else {
        None
    };
    Ok(ExecuteRequest {
        program: source,
        profile,
        seed: execution_seed(options, effect_tape.as_ref())?,
        observe: if options.execution.trace {
            "events"
        } else {
            "none"
        }
        .to_owned(),
        limits: options.execution.limits(),
        execution_mode,
        effect_tape,
        host: crate::physical_session::host_document(&options.execution),
        ..ExecuteRequest::default()
    })
}

fn execution_seed(options: &CliOptions, tape: Option<&Value>) -> Result<i64, CliError> {
    options
        .execution
        .seed
        .or_else(|| {
            tape.and_then(|tape| tape.pointer("/identity/seed"))
                .and_then(Value::as_i64)
        })
        .map_or_else(
            || pseudolearn_host::entropy_seed().map_err(CliError::Operational),
            Ok,
        )
}
