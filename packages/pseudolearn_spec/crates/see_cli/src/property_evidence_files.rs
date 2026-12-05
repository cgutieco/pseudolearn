use crate::{arguments::Arguments, storage};
use see_model::evidence::Evidence;
use std::path::{Path, PathBuf};

pub(crate) fn evidence_path(arguments: &Arguments, subject: &str) -> PathBuf {
    arguments.options.get("output").map_or_else(
        || {
            arguments
                .root
                .join(format!("results/properties-{subject}.json"))
        },
        |output| arguments.root.join(output),
    )
}

pub(crate) fn partial_path(complete: &Path) -> PathBuf {
    let name = complete
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = name.strip_suffix(".json").unwrap_or(&name);
    complete.with_file_name(format!("{stem}.partial.json"))
}

pub(crate) fn save(arguments: &Arguments, evidence: &Evidence) -> Result<String, String> {
    let path = evidence_path(arguments, &evidence.subject);
    storage::artifact(&path, &serde_json::json!(evidence), false)?;
    let count = |verdict: &str| {
        evidence
            .properties
            .iter()
            .filter(|report| report.verdict == verdict)
            .count()
    };
    let (completed, pending, failed) = (count("cumple"), count("pendiente"), count("incumple"));
    if failed > 0 {
        return Err(format!(
            "SEE-PROPERTY: {failed}/{} properties fail; evidence saved",
            evidence.properties.len()
        ));
    }
    Ok(format!(
        "Executed {completed} properties; {pending} pending for unavailable capabilities; evidence saved"
    ))
}

pub(crate) fn save_partial(
    arguments: &Arguments,
    mut evidence: Evidence,
    failure: &str,
) -> Result<String, String> {
    let path = partial_path(&evidence_path(arguments, &evidence.subject));
    evidence.stderr.push_str(failure);
    storage::artifact(&path, &serde_json::json!(evidence), false)?;
    Ok(format!(
        "{failure}; partial evidence saved to {}",
        path.display()
    ))
}
