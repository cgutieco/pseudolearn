use crate::arguments::Arguments;
use see_model::{Corpus, evidence::Conformance};
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) struct AdapterLaunch {
    pub(crate) build: &'static [&'static str],
    pub(crate) binary: &'static str,
    pub(crate) adapter_arguments: &'static [&'static str],
}

pub(crate) struct PreparedAdapter {
    pub(crate) executable: PathBuf,
    arguments: &'static [&'static str],
    directory: PathBuf,
}

impl PreparedAdapter {
    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(&self.executable);
        command.args(self.arguments).current_dir(&self.directory);
        command
    }

    pub(crate) fn artifact_compiler(&self) -> Option<&Path> {
        (self.executable.file_stem().and_then(|stem| stem.to_str()) == Some("pseudo"))
            .then_some(self.executable.as_path())
    }
}

const CLI_DIRECTORY: &str = "../../apps/pseudolearn_cli";
const ENGINE_DIRECTORY: &str = "../pseudolearn_engine";
const ENGINE_BUILD: &[&str] = &[
    "--locked",
    "--release",
    "-p",
    "pseudolearn_conformance",
    "--bin",
    "conformance_adapter",
];
const ENGINE: AdapterLaunch = AdapterLaunch {
    build: ENGINE_BUILD,
    binary: "conformance_adapter",
    adapter_arguments: &[],
};
const SERVICE: AdapterLaunch = AdapterLaunch {
    build: ENGINE_BUILD,
    binary: "conformance_adapter",
    adapter_arguments: &["--subject", "service"],
};
const CLI: AdapterLaunch = AdapterLaunch {
    build: &["--locked", "--bin", "pseudo"],
    binary: "pseudo",
    adapter_arguments: &["--see-adapter"],
};
const AOT: AdapterLaunch = AdapterLaunch {
    build: &["--locked", "--features", "test-host", "--bin", "pseudo"],
    binary: "pseudo",
    adapter_arguments: &["--see-adapter", "aot"],
};
const APP_DIRECTORY: &str = "../../apps/pseudolearn_app";
const APP_ARGUMENTS: &[&str] = &["run", "tool/see_app_adapter.dart"];

fn launch_of(subject: &str) -> Option<(&'static str, &'static AdapterLaunch)> {
    match subject {
        "engine" => Some((ENGINE_DIRECTORY, &ENGINE)),
        "service" => Some((ENGINE_DIRECTORY, &SERVICE)),
        "cli" => Some((CLI_DIRECTORY, &CLI)),
        "aot" => Some((CLI_DIRECTORY, &AOT)),
        _ => None,
    }
}

pub(crate) fn prepared_adapter(root: &Path, subject: &str) -> Result<PreparedAdapter, String> {
    if subject == "app" {
        return Ok(PreparedAdapter {
            executable: PathBuf::from("dart"),
            arguments: APP_ARGUMENTS,
            directory: member_directory(root, APP_DIRECTORY)?,
        });
    }
    let (relative, launch) = launch_of(subject).ok_or("Unknown subject")?;
    let directory = member_directory(root, relative)?;
    Ok(PreparedAdapter {
        executable: crate::adapter_build::built_adapter(launch, &directory)?,
        arguments: launch.adapter_arguments,
        directory,
    })
}

fn member_directory(root: &Path, relative: &str) -> Result<PathBuf, String> {
    root.join(relative)
        .canonicalize()
        .map_err(|error| error.to_string())
}

pub(crate) fn load_bindings(manifest: &Path) -> Result<Conformance, String> {
    let text = std::fs::read_to_string(manifest).map_err(|error| error.to_string())?;
    serde_saphyr::from_str(&text).map_err(|error| error.to_string())
}

pub(crate) fn subject_configuration(
    arguments: &Arguments,
    corpus: &Corpus,
    subject: &str,
) -> Result<(PreparedAdapter, Conformance), String> {
    let manifest = crate::bindings::manifest_path(&arguments.root, subject)
        .ok_or("SEE-BINDING: unknown subject")?;
    let conformance = load_bindings(&manifest)?;
    if conformance.estado == "retirado" {
        return Err(format!(
            "SEE-SUBJECT-RETIRED: {subject} has historical evidence only"
        ));
    }
    if subject != "app" && launch_of(subject).is_none() {
        return Err("Unknown subject".to_owned());
    }
    let errors = see_validation::bindings::check(corpus, &conformance);
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    let adapter = prepared_adapter(&arguments.root, subject)?;
    Ok((adapter, conformance))
}
