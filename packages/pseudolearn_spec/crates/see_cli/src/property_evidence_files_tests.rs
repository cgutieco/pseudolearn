use super::arguments::parse;
use super::property_evidence_files::{evidence_path, partial_path, save, save_partial};
use see_model::evidence::Evidence;
use std::path::{Path, PathBuf};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    Scratch(std::env::temp_dir().join(format!("see-evidence-{}-{name}", std::process::id())))
}

fn evidence() -> Evidence {
    Evidence {
        protocol: "see-protocol/1".to_owned(),
        subject: "aot".to_owned(),
        subject_version: "0.1.0".to_owned(),
        corpus_hashes: Default::default(),
        observations: Vec::new(),
        properties: Vec::new(),
        stderr: "adapter\n".to_owned(),
    }
}

fn words(root: &Path, extra: &[&str]) -> Vec<String> {
    let mut list = vec![
        "conform".to_owned(),
        "--root".to_owned(),
        root.display().to_string(),
    ];
    list.extend(extra.iter().map(|word| (*word).to_owned()));
    list
}

#[test]
fn partial_evidence_never_takes_the_name_of_the_complete_file() {
    assert_eq!(
        partial_path(Path::new("results/properties-aot.json")),
        PathBuf::from("results/properties-aot.partial.json")
    );
    assert_eq!(
        partial_path(Path::new("results/run")),
        PathBuf::from("results/run.partial.json")
    );
}

#[test]
fn a_complete_run_writes_the_subject_evidence_file() -> Result<(), String> {
    let root = scratch("complete");
    let arguments = parse(words(&root.0, &[]))?;
    save(&arguments, &evidence())?;
    assert!(root.0.join("results/properties-aot.json").exists());
    assert_eq!(
        evidence_path(&arguments, "aot"),
        root.0.join("results/properties-aot.json")
    );
    Ok(())
}

#[test]
fn a_failed_run_keeps_its_finished_reports_beside_the_requested_output() -> Result<(), String> {
    let root = scratch("partial");
    let arguments = parse(words(&root.0, &["--output", "results/part.json"]))?;
    let message = save_partial(
        &arguments,
        evidence(),
        "SEE-PROTOCOL: oracle request timeout",
    )?;
    let partial = root.0.join("results/part.partial.json");
    assert!(message.contains("partial evidence saved to"));
    assert!(!root.0.join("results/part.json").exists());
    let saved: Evidence = super::storage::read_json(&partial)?;
    assert_eq!(
        saved.stderr,
        "adapter\nSEE-PROTOCOL: oracle request timeout"
    );
    Ok(())
}
