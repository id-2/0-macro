use super::*;

fn rendered_yaml() -> String {
    publish_sdk()
        .to_string()
        .expect("SDK publish workflow should serialize")
}

#[test]
fn publishes_matching_tags_with_oidc_on_a_github_runner() {
    let yaml = rendered_yaml();

    assert!(yaml.contains(SDK_TAG_PATTERN));
    assert!(yaml.contains("runs-on: ubuntu-latest"));
    assert!(yaml.contains("id-token: write"));
    assert!(yaml.contains("npm publish --access public"));
    assert!(yaml.contains("tag version $version does not match package version $package_version"));
    assert!(yaml.contains("git merge-base --is-ancestor \"$GITHUB_SHA\" origin/main"));
    assert_eq!(
        std::fs::read_to_string(xtask_paths::repo_root().join(".github/workflows/publish-sdk.yml"))
            .expect("committed publish-sdk.yml"),
        format!("{}{yaml}", crate::workflows::disclaimer("publish_sdk")),
    );
}

#[test]
fn recovery_uses_the_same_version_policy_and_dist_tag_as_main() {
    let workflow: serde_yaml::Value =
        serde_yaml::from_str(&rendered_yaml()).expect("parsed recovery workflow");
    let job = &workflow["jobs"]["publish"];
    assert_eq!(job["timeout-minutes"].as_u64(), Some(15));

    let steps = job["steps"].as_sequence().expect("publish steps");
    let resolve = steps
        .iter()
        .find(|step| step["name"].as_str() == Some("Resolve release version"))
        .expect("resolve step");
    assert_eq!(resolve["id"].as_str(), Some("resolve"));
    assert_eq!(
        resolve["run"].as_str(),
        Some("bun scripts/resolve-release.ts")
    );

    let guarded: Vec<(&str, Option<&str>)> = steps
        .iter()
        .filter(|step| {
            matches!(
                step["name"].as_str(),
                Some("Validate SDK" | "Publish package")
            )
        })
        .map(|step| {
            (
                step["name"].as_str().unwrap_or_default(),
                step["if"].as_str(),
            )
        })
        .collect();
    assert_eq!(
        guarded,
        vec![
            (
                "Validate SDK",
                Some("steps.resolve.outputs.release == 'true'")
            ),
            (
                "Publish package",
                Some("steps.resolve.outputs.release == 'true'")
            ),
        ]
    );

    let publish = steps
        .iter()
        .find(|step| step["name"].as_str() == Some("Publish package"))
        .expect("publish step");
    assert_eq!(publish["id"].as_str(), Some("publish"));
    assert_eq!(
        publish["run"].as_str(),
        Some("npm publish --access public --tag \"$DIST_TAG\"")
    );
    assert_eq!(
        publish["env"]["DIST_TAG"].as_str(),
        Some("${{ steps.resolve.outputs.dist_tag }}")
    );
}

#[test]
fn recovery_summary_reports_resolution_noop_and_publication_outcomes() {
    let workflow: serde_yaml::Value =
        serde_yaml::from_str(&rendered_yaml()).expect("parsed recovery workflow");
    let summary = workflow["jobs"]["publish"]["steps"]
        .as_sequence()
        .expect("publish steps")
        .iter()
        .find(|step| step["name"].as_str() == Some("Summarize"))
        .expect("summary step");
    assert_eq!(summary["if"].as_str(), Some("always()"));
    let script = summary["run"].as_str().expect("summary script");
    let reports = [
        ("success", "true", "success"),
        ("success", "true", "failure"),
        ("failure", "false", "skipped"),
        ("success", "false", "skipped"),
    ]
    .map(|(resolved, is_release, published)| {
        let file = tempfile::NamedTempFile::new().expect("summary file");
        let output = std::process::Command::new("bash")
            .args(["-euo", "pipefail", "-c", script])
            .env_remove("BASH_ENV")
            .env("GITHUB_STEP_SUMMARY", file.path())
            .env("RESOLVE_OUTCOME", resolved)
            .env("IS_RELEASE", is_release)
            .env("PUBLISH_OUTCOME", published)
            .env("RELEASE_VERSION", "1.2.3")
            .env("RELEASE_TAG", "sdk-v1.2.3")
            .output()
            .expect("run recovery summary");
        assert!(output.status.success(), "{output:?}");
        std::fs::read_to_string(file.path()).expect("read recovery summary")
    });

    assert_eq!(
        reports,
        [
            "Published @rox-one/sdk@1.2.3 (sdk-v1.2.3)\n",
            "SDK publication was not confirmed for @rox-one/sdk@1.2.3; check npm and the failed step before retrying.\n",
            "SDK release did not resolve successfully; see the failed step above.\n",
            "No SDK release: packages/sdk version 1.2.3 is already published.\n",
        ]
    );
}

#[test]
fn recovery_and_main_cannot_publish_concurrently() {
    let recovery: serde_yaml::Value =
        serde_yaml::from_str(&rendered_yaml()).expect("recovery workflow");
    let main: serde_yaml::Value = serde_yaml::from_str(
        &crate::workflows::release_sdk::release_sdk()
            .to_string()
            .expect("main workflow"),
    )
    .expect("parsed main workflow");

    assert_eq!(recovery["concurrency"], main["concurrency"]);
    assert_eq!(recovery["concurrency"]["cancel-in-progress"], false);
}
