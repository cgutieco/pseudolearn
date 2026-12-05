#![forbid(unsafe_code)]

mod adapter_build;
mod agent_sheet;
mod arguments;
mod bindings;
mod commands;
mod conformance;
mod differential;
mod e10;
mod history;
mod math_contrast;
mod math_verdicts;
mod native_artifacts;
mod native_properties;
mod property_evidence_files;
mod property_execution;
mod property_registry;
mod property_selection;
mod property_sessions;
mod property_worker;
mod property_workers;
mod resources;
mod rule_status;
mod runtime_fixtures;
mod storage;
mod structural_evidence;
mod subject_adapters;
mod target_evidence;
mod target_parity;
mod templates;

fn main() -> std::process::ExitCode {
    match arguments::parse(std::env::args().skip(1).collect()).and_then(commands::run) {
        Ok(output) => {
            println!("{output}");
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod adapter_build_tests;

#[cfg(test)]
mod native_artifacts_tests;

#[cfg(test)]
mod native_properties_tests;

#[cfg(test)]
mod property_evidence_files_tests;

#[cfg(test)]
mod property_worker_tests;

#[cfg(test)]
mod property_workers_tests;

#[cfg(test)]
mod rule_status_tests;

#[cfg(test)]
mod structural_evidence_tests;
