//! `Mail Tests` — the workspace's nextest suite against Postgres and Redis, on
//! the packages a pull request's changes affect, called by `pr_ci` when the PR
//! changes mail code ([`PATHS`]). Generated into `mail_tests.yml`.
//!
//! The rest of the Rust suite runs only in `main_tests`. The mail service's
//! test binary needs more memory to compile than most local machines have, so
//! a mail change runs its service and PostgreSQL tests on the PR head instead
//! of first after the merge. The path check and test job are
//! `code_check_cloud_storage`'s, against the PR's base; the mail service and
//! outbound crate, which hold the import tests, are always selected
//! ([`SUITE`]), also when only this workflow changes.

use gh_workflow::{Event, Workflow, WorkflowCall};
use xtask_paths::RepoGlob;

use crate::workflows::code_check_cloud_storage::Suite;
use crate::workflows::steps::FluentBuilder;
use crate::workflows::{code_check_cloud_storage, vars};

#[cfg(test)]
mod test;

/// The mail code whose tests gate a pull request.
pub const PATHS: &[RepoGlob<'static>] = &[
    xtask_paths::repo_glob!("services/email_service/**"),
    xtask_paths::repo_glob!("crates/email/**"),
    xtask_paths::repo_glob!(".github/workflows/mail_tests.yml"),
];

/// This workflow's file, and the packages every run tests.
const SUITE: Suite = Suite {
    paths: &[xtask_paths::repo_glob!(".github/workflows/mail_tests.yml")],
    packages: "email_service email_outbound",
};

/// `Mail Tests`: the nextest suite on the packages the PR's changes affect.
pub fn mail_tests() -> Workflow {
    Workflow::new("Mail Tests")
        .on(Event::default().workflow_call(
            // The test job picks its caches by this input; a PR leaves it unset.
            WorkflowCall::default().add_input(vars::MAIN_CACHES_INPUT, vars::main_caches_input()),
        ))
        .map(vars::with_global_env)
        .add_job(
            code_check_cloud_storage::PATH_CHECK,
            code_check_cloud_storage::path_check_for(&SUITE),
        )
        .add_job(
            code_check_cloud_storage::TEST,
            code_check_cloud_storage::test(),
        )
}
