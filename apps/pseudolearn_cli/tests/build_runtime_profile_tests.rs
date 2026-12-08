#![forbid(unsafe_code)]

#[path = "../build_runtime_profile.rs"]
mod build_runtime_profile;

use build_runtime_profile::{RUNTIME_PROFILE, cargo_rustc_arguments, static_library_path};
use std::path::Path;

#[test]
fn cargo_arguments_use_the_aot_runtime_profile_without_test_host() {
    let arguments = cargo_rustc_arguments("aarch64-apple-darwin", false);
    assert!(
        arguments
            .windows(2)
            .any(|pair| pair == ["--profile", RUNTIME_PROFILE])
    );
    assert!(!arguments.iter().any(|argument| argument == "--release"));
    assert!(!arguments.iter().any(|argument| argument == "test-host"));
    assert_eq!(
        static_library_path(
            Path::new("target"),
            "aarch64-apple-darwin",
            "libpseudolearn_aot_rt.a"
        ),
        Path::new("target/aarch64-apple-darwin/aot-runtime/libpseudolearn_aot_rt.a")
    );
}

#[test]
fn cargo_arguments_preserve_test_host_feature_when_enabled() {
    let arguments = cargo_rustc_arguments("aarch64-apple-darwin", true);
    assert!(
        arguments
            .windows(2)
            .any(|pair| pair == ["--profile", RUNTIME_PROFILE])
    );
    assert!(
        arguments
            .windows(2)
            .any(|pair| pair == ["--features", "test-host"])
    );
}
