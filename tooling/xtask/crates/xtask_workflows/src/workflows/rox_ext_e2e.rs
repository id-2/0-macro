//! `Extensions end-to-end` — the extensions browser suite
//! (`apps/web/tests/rox-ext`): the built web app in Chromium against one
//! instance of the local stack (`just stack up`), signed in as the personas
//! of `seed/scenarios/rox-ext-stage1.json`. It runs the 50-package catalog
//! matrix and the chains and UI specs; the performance benchmark and the
//! Passwords spec stay manual until they have thresholds. Generated into
//! `rox_ext_e2e.yml`.
//!
//! It runs on pull requests to `main` and pushes to `main` that change
//! extension code ([`PATHS`]), and by hand (`workflow_dispatch`). It is not
//! part of `PR CI` and not a required check, so a red run blocks no merge.
//! The stack is every service built from the commit under test, as in the
//! channels suite (`channels_e2e.rs`).

use gh_workflow::expr::typed::{Bool, Expr, StepHandle, always, cancelled, failure};
use gh_workflow::{
    Event, Job, Level, Permissions, PullRequest, Push, Run, Step, Use, Workflow, WorkflowDispatch,
};
use xtask_paths::RepoGlob;

use crate::workflows::{
    code_check_cloud_storage, email_e2e, runners,
    steps::{self, FluentBuilder},
    vars, web_app_check_main,
};

/// Files whose change runs the suite: the extension packages and their host,
/// the SDK, the server crates, the signed catalog, the suite and its seed.
pub const PATHS: &[RepoGlob<'static>] = &[
    xtask_paths::repo_glob!("apps/web/src/extensions/**"),
    xtask_paths::repo_glob!("apps/web/src/lib/extension-host/**"),
    xtask_paths::repo_glob!("apps/web/src/features/extensions/**"),
    xtask_paths::repo_glob!("apps/web/tests/rox-ext/**"),
    xtask_paths::repo_glob!("packages/extension-sdk/**"),
    xtask_paths::repo_glob!("crates/extensions/**"),
    xtask_paths::repo_glob!("extensions/**"),
    xtask_paths::repo_glob!("tooling/seed_cli/seed/scenarios/rox-ext-stage1.json"),
    xtask_paths::repo_glob!("tooling/xtask/crates/xtask_workflows/src/workflows/rox_ext_e2e.rs"),
    xtask_paths::repo_glob!(
        "tooling/xtask/crates/xtask_workflows/src/workflows/scripts/rox_ext_e2e.sh"
    ),
    xtask_paths::repo_glob!(".github/workflows/rox_ext_e2e.yml"),
];

/// The stack instance the job starts: its own Compose project and ports.
const INSTANCE: &str = "rox-ext-e2e";

/// Minutes the job may take: the channels suite's stack bring-up (about 18
/// warm) plus the suite.
const JOB_MINUTES: u32 = 60;

/// Minutes the suite's step may take. Less than the job's, so that running out
/// of time fails the step and leaves the job time to collect the stack's logs,
/// upload them and seal the cargo target.
const SUITE_MINUTES: u32 = 45;

/// The step that dates the checkout, which the seal depends on.
const REUSE_STEP: StepHandle<()> = StepHandle::new("reuse", ());

/// Where the stack's logs are written when a test fails.
const STACK_LOGS: xtask_paths::RuntimePath<'static> =
    xtask_paths::runtime_path!("target/rox-ext-e2e/stack");

/// Where the suite leaves its report and the traces of its failed tests
/// (`ROX_EVIDENCE_DIR` in `scripts/rox_ext_e2e.sh`).
const RESULTS: xtask_paths::RuntimePath<'static> =
    xtask_paths::runtime_path!("target/rox-ext-e2e/evidence");

/// A run that failed or was cancelled, which is what a job out of time is.
fn not_green() -> Expr<Bool> {
    failure().or(cancelled())
}

/// Build the workflow.
pub fn rox_ext_e2e() -> Workflow {
    let push = PATHS
        .iter()
        .fold(Push::default().add_branch("main"), |push, path| {
            push.add_path(path.as_str())
        });
    let pull_request = PATHS
        .iter()
        .fold(PullRequest::default().add_branch("main"), |pr, path| {
            pr.add_path(path.as_str())
        });

    Workflow::new("Extensions end-to-end")
        .permissions(Permissions {
            contents: Some(Level::Read),
            ..Default::default()
        })
        .on(Event::default()
            .push(push)
            .pull_request(pull_request)
            .workflow_dispatch(WorkflowDispatch::default()))
        .concurrency(email_e2e::concurrency("rox-ext-e2e"))
        .map(vars::with_global_env)
        .add_job("suite", suite())
}

/// Build the services and the web app, start the stack, run the suite.
fn suite() -> Job {
    Job::default()
        .name("Extensions end-to-end")
        .timeout_minutes(JOB_MINUTES)
        .runs_on(runners::Runner::Large.with_cache_tag(vars::CI_CACHE_TAG))
        .map(code_check_cloud_storage::with_test_compile_env)
        .add_env(("SQLX_OFFLINE", "true"))
        .add_env(("SCCACHE_IDLE_TIMEOUT", "0"))
        .add_env(("ROX_EXT_E2E_INSTANCE", INSTANCE))
        .add_step(steps::checkout(false, false))
        .add_step(steps::mount_cache_volume())
        .add_step(steps::reuse_cargo_target().id(REUSE_STEP.id()))
        .add_step(steps::setup_nix_with_seed())
        .add_step(steps::setup_reqs_web("Setup", true))
        .add_step(steps::configure_namespace_sccache(vars::CI_SCCACHE_NAME))
        .add_step(steps::start_sccache_server())
        .add_step(steps::code_mode_assets())
        .add_step(run_suite())
        .add_step(stack_logs())
        .add_step(upload("rox-ext-e2e-stack-logs", STACK_LOGS))
        .add_step(upload("rox-ext-e2e-results", RESULTS))
        .add_step(steps::show_sccache_stats())
        .add_step(steps::teardown_nix())
        .add_step(
            // Also after a red or cancelled run, as in the channels suite: units a
            // job built and did not seal make the next job rebuild every crate.
            steps::seal_cargo_target()
                .if_condition(always().and(REUSE_STEP.outcome().eq("success"))),
        )
}

/// Start the stack, seed the personas and run the specs.
fn run_suite() -> Step<Run> {
    web_app_check_main::with_pr_wasm_env(
        Step::new("run the extensions suite")
            .run(include_str!("scripts/rox_ext_e2e.sh"))
            .timeout_minutes(SUITE_MINUTES),
    )
}

/// What every container of the stack logged, and how its start went.
fn stack_logs() -> Step<Run> {
    Step::new("collect the stack's logs")
        .run(format!(
            "mkdir -p {logs}\n\
             docker compose -p macro-{INSTANCE} logs --no-color > {logs}/containers.log 2>&1 || true\n\
             cp infra/local/generated/{INSTANCE}/run/*.log {logs}/ 2>/dev/null || true",
            logs = STACK_LOGS.as_str(),
        ))
        .if_condition(not_green())
}

fn upload(name: &str, path: xtask_paths::RuntimePath<'static>) -> Step<Use> {
    steps::upload_artifact(name, path)
        .add_with(("if-no-files-found", "ignore"))
        .add_with(("retention-days", 7))
        .if_condition(not_green())
}
