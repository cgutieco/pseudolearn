use super::native_artifacts::{ArtifactRequest, check, sandbox_name};
use see_model::properties::{PropertyBinding, PropertyExecutor};
use serde_json::json;
use std::path::Path;

#[test]
fn sandboxes_differ_by_executor_and_sample() {
    let first = sandbox_name(7, PropertyExecutor::NativeLinking, 3);
    assert_ne!(first, sandbox_name(7, PropertyExecutor::NativeExit, 3));
    assert_ne!(first, sandbox_name(7, PropertyExecutor::NativeLinking, 4));
    assert_ne!(first, sandbox_name(8, PropertyExecutor::NativeLinking, 3));
    assert!(first.starts_with("see_native_7_"));
}

#[test]
fn sandbox_names_cover_the_sample_bounds() {
    assert!(sandbox_name(1, PropertyExecutor::NativeCleanup, 0).ends_with("_0"));
    assert!(
        sandbox_name(1, PropertyExecutor::NativeCleanup, u32::MAX)
            .ends_with(&format!("_{}", u32::MAX))
    );
}

#[test]
fn a_missing_compiler_is_an_operational_error_not_a_failed_property() {
    let binding = PropertyBinding {
        reference: "RT.LINKING@1.0.0#P1".to_owned(),
        executor: PropertyExecutor::NativeLinking,
        seed: 1,
        samples: 1,
    };
    let request = json!({"program":"Algoritmo P\nFinAlgoritmo\n","profile":"es"});
    let result = check(&ArtifactRequest {
        binding: &binding,
        request: &request,
        expected: &json!({"output":""}),
        pseudo: Path::new("/missing/see-artifact-compiler/pseudo"),
        sample: 0,
    });
    assert!(result.is_err_and(|error| error.contains("does not exist")));
}
