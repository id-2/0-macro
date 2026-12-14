use super::*;

fn rendered_yaml() -> String {
    release_sdk()
        .to_string()
        .expect("SDK release workflow should serialize")
}

#[test]
fn releases_from_main_when_the_manifest_version_rises() {
    let yaml = rendered_yaml();

    assert!(yaml.contains("packages/sdk/package.json"));
    assert!(yaml.contains("runs-on: ubuntu-latest"));
    assert!(yaml.contains("id-token: write"));
    assert!(yaml.contains("contents: write"));
    assert!(yaml.contains("npm publish --access public"));
}

/// The release policy lives in TypeScript; the workflow only reads its outputs.
#[test]
fn delegates_the_release_decision_to_the_sdk_script() {
    let yaml = rendered_yaml();

    assert!(yaml.contains("bun scripts/resolve-release.ts"));
    assert!(yaml.contains("steps.resolve.outputs.release == 'true'"));
}

#[test]
fn installs_dependencies_before_resolving() {
    let yaml = rendered_yaml();

    let install = yaml.find("bun install").expect("install step");
    let resolve = yaml
        .find("bun scripts/resolve-release.ts")
        .expect("resolve step");
    assert!(
        install < resolve,
        "the resolver imports semver, so dependencies must already be installed"
    );
}

#[test]
fn tags_only_after_a_successful_publish() {
    let yaml = rendered_yaml();

    let publish = yaml
        .find("npm publish --access public")
        .expect("publish step");
    let tag = yaml.find("git push origin").expect("tag step");
    assert!(
        publish < tag,
        "the release tag must be pushed after npm publish"
    );
}

#[test]
fn summary_distinguishes_failed_publication_resolution_and_tagging() {
    let workflow: serde_yaml::Value =
        serde_yaml::from_str(&rendered_yaml()).expect("parsed workflow");
    let summary = workflow["jobs"]["release"]["steps"]
        .as_sequence()
        .expect("release steps")
        .iter()
        .find(|step| step["name"].as_str() == Some("Summarize"))
        .expect("summary step");
    let script = summary["run"].as_str().expect("summary script");
    let reports = [
        ("success", "true", "success", "success"),
        ("success", "true", "failure", "skipped"),
        ("failure", "false", "skipped", "skipped"),
        ("success", "false", "skipped", "skipped"),
        ("success", "true", "success", "failure"),
    ]
    .map(|(resolved, is_release, published, tagged)| {
        let file = tempfile::NamedTempFile::new().expect("summary file");
        let output = std::process::Command::new("bash")
            .args(["-euo", "pipefail", "-c", script])
            .env_remove("BASH_ENV")
            .env("GITHUB_STEP_SUMMARY", file.path())
            .env("RESOLVE_OUTCOME", resolved)
            .env("IS_RELEASE", is_release)
            .env("PUBLISH_OUTCOME", published)
            .env("TAG_OUTCOME", tagged)
            .env("RELEASE_VERSION", "1.2.3")
            .env("RELEASE_TAG", "sdk-v1.2.3")
            .output()
            .expect("run release summary");
        assert!(output.status.success(), "{output:?}");
        std::fs::read_to_string(file.path()).expect("read release summary")
    });

    assert_ne!(reports[0], reports[1], "failed publish is not success");
    assert_ne!(reports[2], reports[3], "rejected version is not published");
    assert_ne!(reports[0], reports[4], "failed tagging must remain visible");
    assert!(!reports[1].starts_with("Published "));
}
