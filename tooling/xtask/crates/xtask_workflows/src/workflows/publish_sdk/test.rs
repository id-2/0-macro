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
}

#[test]
fn recovery_uses_the_same_version_policy_and_dist_tag_as_main() {
    let yaml = rendered_yaml();

    assert!(yaml.contains("bun scripts/resolve-release.ts"));
    assert!(yaml.contains("steps.resolve.outputs.release == 'true'"));
    assert!(yaml.contains("npm publish --access public --tag \"$DIST_TAG\""));
    assert!(yaml.contains("DIST_TAG: ${{ steps.resolve.outputs.dist_tag }}"));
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
