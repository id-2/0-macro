//! `Release SDK` — publishes `@rox-one/sdk` when a merge to `main` raises the
//! version in `packages/sdk/package.json`. Generated into `release-sdk.yml`.
//!
//! The version bump rides in the PR that changes the SDK, so `main` and npm
//! never disagree and a release needs no second PR or bot commit (the `main`
//! ruleset has no bypass actors, so a workflow cannot push one anyway). npm is
//! the source of truth for "already released": an unchanged version resolves to
//! a no-op, and the `sdk-v*` tag is written *after* a successful publish, which
//! makes the tag a record of what shipped rather than the trigger.
//!
//! What counts as a releasable version lives in `packages/sdk/scripts/release.ts`
//! so `just bump` and this workflow apply one policy, comparing with `semver`
//! rather than shell.
//!
//! [`publish_sdk`](super::publish_sdk) keeps its tag trigger as the manual
//! recovery path. A tag pushed from here uses `GITHUB_TOKEN`, which by design
//! does not start another workflow run. Both entry points share a concurrency
//! group and version policy, including manually pushed recovery tags.

use gh_workflow::expr::typed::{Flag, StepHandle, StepOutput, Str, always};
use gh_workflow::{
    Concurrency, Event, Job, Level, Permissions, Push, Run, Step, Use, Workflow, ZizmorRule,
};

use crate::workflows::actions::ActionsSetupNode;
use crate::workflows::steps;

#[cfg(test)]
mod test;

pub(crate) const PACKAGE_NAME: &str = "@rox-one/sdk";
const REGISTRY: &str = "https://registry.npmjs.org";

/// Serialize every publisher of this package, regardless of trigger or ref.
pub(crate) const PUBLISH_CONCURRENCY: &str = "sdk-npm-publish";

const PUBLISH: StepHandle<()> = StepHandle::new("publish", ());
const TAG: StepHandle<()> = StepHandle::new("tag", ());

/// Build the workflow.
pub fn release_sdk() -> Workflow {
    Workflow::new("Release SDK")
        .on(Event::default().push(
            Push::default()
                .add_branch("main")
                .add_path(xtask_paths::repo_glob!("packages/sdk/package.json"))
                .add_path(xtask_paths::repo_glob!(".github/workflows/release-sdk.yml")),
        ))
        .concurrency(
            // A cancelled publish could orphan its tag. Queue order is not
            // guaranteed, so the resolver also rejects older versions.
            Concurrency::new(PUBLISH_CONCURRENCY).cancel_in_progress(false),
        )
        .add_job("release", release())
}

fn release() -> Job {
    Job::default()
        .timeout_minutes(15u32)
        .name("Release @rox-one/sdk")
        // npm trusted publishing only supports GitHub-hosted runners.
        .runs_on("ubuntu-latest")
        .permissions(
            Permissions::default()
                // `contents: write` pushes the release tag.
                .contents(Level::Write)
                .id_token(Level::Write),
        )
        .add_step(steps::checkout(true, true).zizmor_ignore(
            ZizmorRule::Artipacked,
            "pushes the release tag with the persisted token",
        ))
        .add_step(steps::setup_bun_action().bun_version(steps::SDK_BUN_VERSION))
        .add_step(setup_node())
        .add_step(setup_npm())
        .add_step(install_dependencies())
        .add_step(resolve_release())
        .add_step(guard(validate()))
        .add_step(guard(publish_package()))
        .add_step(guard(tag_release()))
        .add_step(summarize())
}

pub(crate) struct ResolveOutputs {
    /// Whether this push releases a new version.
    pub release: StepOutput<Flag>,
    /// The `packages/sdk` version.
    pub version: StepOutput<Str>,
    /// The release's `sdk-v*` git tag.
    pub tag: StepOutput<Str>,
    /// The npm dist-tag to publish under.
    pub dist_tag: StepOutput<Str>,
}

/// The step that decides whether this push is a release.
pub(crate) const RESOLVE: StepHandle<ResolveOutputs> = StepHandle::new(
    "resolve",
    ResolveOutputs {
        release: StepOutput::new("resolve", "release"),
        version: StepOutput::new("resolve", "version"),
        tag: StepOutput::new("resolve", "tag"),
        dist_tag: StepOutput::new("resolve", "dist_tag"),
    },
);

/// Every step after the resolver runs only for an actual release.
pub(crate) fn guard(step: Step<Run>) -> Step<Run> {
    step.if_condition(RESOLVE.outputs.release.read().is_set())
}

fn setup_node() -> Step<Use> {
    ActionsSetupNode::new("Setup Node")
        .node_version("24")
        .registry_url(REGISTRY)
        .step()
}

fn setup_npm() -> Step<Run> {
    Step::new("Setup npm").run("npm install --global 'npm@^11.5.1'")
}

/// Decide whether this push is a release. The policy and its semver
/// comparisons live in `packages/sdk/scripts/release.ts`, shared with
/// `just bump` and unit-tested, so this step stays a single call.
pub(crate) fn resolve_release() -> Step<Run> {
    Step::new("Resolve release version")
        .run("bun scripts/resolve-release.ts")
        .working_directory(xtask_paths::repo_dir!("packages/sdk"))
        .id(RESOLVE.id())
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
        .add_env(("DIST_TAG", RESOLVE.outputs.dist_tag.read()))
}

/// Tag only once npm has the version, so a `sdk-v*` tag always names a commit
/// that actually shipped. A lightweight tag needs no committer identity.
fn tag_release() -> Step<Run> {
    Step::new("Tag the release")
        .run(indoc::indoc! {r#"
            set -euo pipefail
            git tag "$RELEASE_TAG" "$GITHUB_SHA"
            git push origin "refs/tags/$RELEASE_TAG"
        "#})
        .id(TAG.id())
        .add_env(("RELEASE_TAG", RESOLVE.outputs.tag.read()))
}

fn summarize() -> Step<Run> {
    Step::new("Summarize")
        .run(indoc::indoc! {r#"
            if [ "$RESOLVE_OUTCOME" != success ]; then
              echo "SDK release did not resolve successfully; see the failed step above." >> "$GITHUB_STEP_SUMMARY"
            elif [ "$IS_RELEASE" != true ]; then
              echo "No SDK release: packages/sdk version $RELEASE_VERSION is already published." >> "$GITHUB_STEP_SUMMARY"
            elif [ "$PUBLISH_OUTCOME" != success ]; then
              echo "SDK publication was not confirmed for PACKAGE_NAME@$RELEASE_VERSION; check npm and the failed step before retrying." >> "$GITHUB_STEP_SUMMARY"
            elif [ "$TAG_OUTCOME" != success ]; then
              echo "Published PACKAGE_NAME@$RELEASE_VERSION, but release tag $RELEASE_TAG was not confirmed; check the tag step." >> "$GITHUB_STEP_SUMMARY"
            else
              echo "Published PACKAGE_NAME@$RELEASE_VERSION ($RELEASE_TAG)" >> "$GITHUB_STEP_SUMMARY"
            fi
        "#}
        .replace("PACKAGE_NAME", PACKAGE_NAME))
        .if_condition(always())
        .add_env(("RESOLVE_OUTCOME", RESOLVE.outcome()))
        .add_env(("PUBLISH_OUTCOME", PUBLISH.outcome()))
        .add_env(("TAG_OUTCOME", TAG.outcome()))
        .add_env(("IS_RELEASE", RESOLVE.outputs.release.read()))
        .add_env(("RELEASE_VERSION", RESOLVE.outputs.version.read()))
        .add_env(("RELEASE_TAG", RESOLVE.outputs.tag.read()))
}
