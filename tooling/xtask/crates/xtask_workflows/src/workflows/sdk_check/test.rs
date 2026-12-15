use super::*;

fn rendered_yaml() -> String {
    sdk_check()
        .to_string()
        .expect("SDK check workflow should serialize")
}

/// Merges to `main` publish, so the package suite has to guard them too.
#[test]
fn checks_the_package_in_pr_ci_and_on_main() {
    let yaml = rendered_yaml();

    assert!(yaml.contains("check-package"));
    assert!(yaml.contains("workflow_call:"));
    assert!(yaml.contains("push:"));
}

#[test]
fn the_package_job_needs_no_rust_toolchain() {
    let yaml = rendered_yaml();

    assert!(yaml.contains("bun install --frozen-lockfile"));
    assert!(!yaml.contains("setup-nix"));
    assert!(!yaml.contains("sccache"));
    assert!(
        !yaml.contains("crates/**"),
        "Rust changes reach the SDK through the web app's Generated Code Check: {yaml}"
    );
}

#[test]
fn pr_package_checks_have_no_inherited_secrets_or_publishing_permissions() {
    let workflow: serde_yaml::Value = serde_yaml::from_str(&rendered_yaml()).expect("SDK workflow");
    let pr: serde_yaml::Value = serde_yaml::from_str(
        &crate::workflows::pr_ci::pr_ci()
            .to_string()
            .expect("PR workflow"),
    )
    .expect("parsed PR workflow");

    assert!(
        pr["jobs"]["sdk"].is_mapping(),
        "PR CI must define the SDK job"
    );
    assert!(pr["jobs"]["sdk"]["secrets"].is_null());
    assert_eq!(
        workflow["jobs"]["check-package"]["permissions"],
        serde_yaml::from_str::<serde_yaml::Value>("contents: read").expect("read-only permissions")
    );
}
