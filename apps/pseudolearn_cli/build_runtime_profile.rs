use std::path::{Path, PathBuf};

pub const RUNTIME_PROFILE: &str = "aot-runtime";

pub fn cargo_rustc_arguments(triple: &str, test_host: bool) -> Vec<String> {
    let mut arguments = vec![
        "rustc".to_owned(),
        "--profile".to_owned(),
        RUNTIME_PROFILE.to_owned(),
        "--locked".to_owned(),
        "--jobs".to_owned(),
        "1".to_owned(),
        "-p".to_owned(),
        "pseudolearn_aot_rt".to_owned(),
        "--lib".to_owned(),
        "--crate-type".to_owned(),
        "staticlib".to_owned(),
        "--target".to_owned(),
        triple.to_owned(),
    ];
    if test_host {
        arguments.push("--features".to_owned());
        arguments.push("test-host".to_owned());
    }
    arguments
}

pub fn static_library_path(target_directory: &Path, triple: &str, library_name: &str) -> PathBuf {
    target_directory
        .join(triple)
        .join(RUNTIME_PROFILE)
        .join(library_name)
}
