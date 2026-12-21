//! `Publish SDK` — manual recovery path triggered when an `sdk-v*` tag is
//! pushed. Validates and publishes `@rox-one/sdk` only when the release
//! resolver finds the tagged version unpublished on npm, and otherwise exits as
//! a summarized no-op. Generated into `publish-sdk.yml`.

use gh_workflow::expr::typed::{StepHandle, always};
use gh_workflow::{Concurrency, Event, Job, Level, Permissions, Push, Run, Step, Use, Workflow};

use crate::workflows::actions::ActionsSetupNode;
use crate::workflows::{release_sdk, steps};

#[cfg(test)]
mod test;

const SDK_TAG_PATTERN: &str = "sdk-v*";
const PUBLISH: StepHandle<()> = StepHandle::new("publish", ());

/// Build the workflow.
pub fn publish_sdk() -> Workflow {
    Workflow::new("Publish SDK")
        .on(Event::default().push(Push::default().add_tag(SDK_TAG_PATTERN)))
        .concurrency(Concurrency::new(release_sdk::PUBLISH_CONCURRENCY).cancel_in_progress(false))
        .add_job("publish", publish())
}

fn publish() -> Job {
    Job::default()
        .timeout_minutes(15u32)
        .name("Publish @rox-one/sdk")
        // npm trusted publishing only supports GitHub-hosted runners.
        .runs_on("ubuntu-latest")
        .permissions(
            Permissions::default()
                .contents(Level::Read)
                .id_token(Level::Write),
        )
        .add_step(steps::checkout(true, false))
        .add_step(steps::setup_bun_action().bun_version(steps::SDK_BUN_VERSION))
        .add_step(setup_node())
        .add_step(setup_npm())
        .add_step(verify_release())
        .add_step(install_dependencies())
        .add_step(release_sdk::resolve_release())
        .add_step(release_sdk::guard(validate()))
        .add_step(release_sdk::guard(publish_package()))
        .add_step(summarize())
}

fn setup_node() -> Step<Use> {
    ActionsSetupNode::new("Setup Node")
        .node_version("24")
        .registry_url("https://registry.npmjs.org")
        .step()
}

fn setup_npm() -> Step<Run> {
    Step::new("Setup npm").run("npm install --global 'npm@^11.5.1'")
}

fn verify_release() -> Step<Run> {
    Step::new("Verify release tag").run(indoc::indoc! {r#"
        version="${GITHUB_REF_NAME#sdk-v}"
        package_version="$(node -p "require('./packages/sdk/package.json').version")"

        if [ "$version" != "$package_version" ]; then
          echo "tag version $version does not match package version $package_version"
          exit 1
        fi

        if ! git merge-base --is-ancestor "$GITHUB_SHA" origin/main; then
          echo "release commit $GITHUB_SHA is not on main"
          exit 1
        fi
    "#})
}

fn install_dependencies() -> Step<Run> {
    Step::new("Install dependencies")
        .run("bun install --frozen-lockfile")
        .working_directory(xtask_paths::repo_dir!("packages/sdk"))
}

fn validate() -> Step<Run> {
    Step::new("Validate SDK")
        .run("bun run check && bun test && bun run coverage && bun run build && bun run check:pack")
        .working_directory(xtask_paths::repo_dir!("packages/sdk"))
}

fn publish_package() -> Step<Run> {
    Step::new("Publish package")
        .run("npm publish --access public --tag \"$DIST_TAG\"")
        .id(PUBLISH.id())
        .working_directory(xtask_paths::repo_dir!("packages/sdk"))
        .add_env(("DIST_TAG", release_sdk::RESOLVE.outputs.dist_tag.read()))
}

fn summarize() -> Step<Run> {
    Step::new("Summarize")
        .run(
            indoc::indoc! {r#"
                if [ "$RESOLVE_OUTCOME" != success ]; then
                  echo "SDK release did not resolve successfully; see the failed step above." >> "$GITHUB_STEP_SUMMARY"
                elif [ "$IS_RELEASE" != true ]; then
                  echo "No SDK release: packages/sdk version $RELEASE_VERSION is already published." >> "$GITHUB_STEP_SUMMARY"
                elif [ "$PUBLISH_OUTCOME" != success ]; then
                  echo "SDK publication was not confirmed for PACKAGE_NAME@$RELEASE_VERSION; check npm and the failed step before retrying." >> "$GITHUB_STEP_SUMMARY"
                else
                  echo "Published PACKAGE_NAME@$RELEASE_VERSION ($RELEASE_TAG)" >> "$GITHUB_STEP_SUMMARY"
                fi
            "#}
            .replace("PACKAGE_NAME", release_sdk::PACKAGE_NAME),
        )
        .if_condition(always())
        .add_env(("RESOLVE_OUTCOME", release_sdk::RESOLVE.outcome()))
        .add_env(("PUBLISH_OUTCOME", PUBLISH.outcome()))
        .add_env(("IS_RELEASE", release_sdk::RESOLVE.outputs.release.read()))
        .add_env(("RELEASE_VERSION", release_sdk::RESOLVE.outputs.version.read()))
        .add_env(("RELEASE_TAG", release_sdk::RESOLVE.outputs.tag.read()))
}
