use super::adapter_build::{built_adapter, executable_from_messages};
use super::subject_adapters::AdapterLaunch;
use std::path::PathBuf;

const LIBRARY: &str =
    r#"{"reason":"compiler-artifact","target":{"name":"pseudo","kind":["lib"]},"executable":null}"#;
const BINARY: &str = r#"{"reason":"compiler-artifact","target":{"name":"pseudo","kind":["bin"]},"executable":"/work/target/debug/pseudo"}"#;
const OTHER: &str = r#"{"reason":"compiler-artifact","target":{"name":"xtask","kind":["bin"]},"executable":"/work/target/debug/xtask"}"#;
const FINISHED: &str = r#"{"reason":"build-finished","success":true}"#;

#[test]
fn the_requested_binary_is_located_in_the_cargo_messages() {
    let messages = [LIBRARY, BINARY, FINISHED].join("\n");
    assert_eq!(
        executable_from_messages(&messages, "pseudo"),
        Ok(PathBuf::from("/work/target/debug/pseudo"))
    );
}

#[test]
fn a_missing_executable_is_an_adapter_build_error() {
    let messages = [LIBRARY, "not json", OTHER, FINISHED].join("\n");
    let failure = executable_from_messages(&messages, "pseudo")
        .err()
        .unwrap_or_default();
    assert!(failure.starts_with("SEE-ADAPTER-BUILD: pseudo was not produced"));
}

#[test]
fn invalid_lines_are_ignored_and_the_last_matching_artifact_wins() {
    let later = BINARY.replace(
        "/work/target/debug/pseudo",
        "/work/target/debug/pseudo-later",
    );
    let messages = ["{broken", BINARY, OTHER, &later].join("\n");
    assert_eq!(
        executable_from_messages(&messages, "pseudo"),
        Ok(PathBuf::from("/work/target/debug/pseudo-later"))
    );
    assert_eq!(
        executable_from_messages(&messages, "xtask"),
        Ok(PathBuf::from("/work/target/debug/xtask"))
    );
}

#[test]
fn empty_cargo_output_produces_no_executable() {
    assert!(executable_from_messages("", "conformance_adapter").is_err());
}

#[test]
fn a_failing_cargo_build_is_reported_before_looking_for_the_executable() {
    let directory = std::env::temp_dir().join(format!("see-adapter-build-{}", std::process::id()));
    let _created = std::fs::create_dir_all(&directory);
    let launch = AdapterLaunch {
        build: &["--locked", "--bin", "pseudo"],
        binary: "pseudo",
        adapter_arguments: &[],
    };
    let failure = built_adapter(&launch, &directory).err().unwrap_or_default();
    let _removed = std::fs::remove_dir_all(&directory);
    assert!(
        failure.starts_with("SEE-ADAPTER-BUILD: cargo build of pseudo failed with"),
        "{failure}"
    );
}
