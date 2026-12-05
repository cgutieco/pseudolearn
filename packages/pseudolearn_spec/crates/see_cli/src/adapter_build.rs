use crate::subject_adapters::AdapterLaunch;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(crate) fn built_adapter(launch: &AdapterLaunch, directory: &Path) -> Result<PathBuf, String> {
    let output = Command::new("cargo")
        .arg("build")
        .args(launch.build)
        .arg("--message-format=json-render-diagnostics")
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| format!("SEE-ADAPTER-BUILD: cargo did not start: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "SEE-ADAPTER-BUILD: cargo build of {} failed with {}",
            launch.binary, output.status
        ));
    }
    executable_from_messages(&String::from_utf8_lossy(&output.stdout), launch.binary)
}

pub(crate) fn executable_from_messages(messages: &str, binary: &str) -> Result<PathBuf, String> {
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| {
            message.get("reason").and_then(Value::as_str) == Some("compiler-artifact")
                && message.pointer("/target/name").and_then(Value::as_str) == Some(binary)
        })
        .filter_map(|message| {
            message
                .get("executable")
                .and_then(Value::as_str)
                .map(PathBuf::from)
        })
        .next_back()
        .ok_or_else(|| format!("SEE-ADAPTER-BUILD: {binary} was not produced"))
}
