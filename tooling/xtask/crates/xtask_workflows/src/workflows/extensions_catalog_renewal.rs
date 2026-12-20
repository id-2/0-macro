//! `extensions catalog renewal` — daily on `main`. Generated into
//! `extensions_catalog_renewal.yml`.
//!
//! The signed revocation list lives 7 days and the index 30
//! (`crates/extensions/extension_catalog`). Once either is within 4 days of
//! expiry, the job renews both with the production key from the
//! `EXTENSIONS_CATALOG_SIGNING_KEY` secret and opens a pull request from
//! `extensions/catalog-renewal`. The catalog reaches the service in its image,
//! so the renewal counts only after that pull request merges and deploys.
//!
//! The last step fails when a document on `main` expires within 3 days, so a
//! missing secret or an unmerged renewal posts to Macro Alerts before clients
//! refuse the catalog. Runbook: `docs/runbooks/extensions-catalog-signing.md`.

use gh_workflow::expr::typed::{failure, github};
use gh_workflow::{
    Event, Job, Level, Permissions, Run, Schedule, Step, Workflow, WorkflowDispatch, ZizmorRule,
};

use crate::workflows::{runners, steps, vars};

/// The curator CLI with its `cli` feature.
const CATALOG_CLI: &str =
    "cargo run --quiet -p extension_catalog --features cli --bin extension-catalog --";

/// Build the workflow.
pub fn extensions_catalog_renewal() -> Workflow {
    Workflow::new("extensions catalog renewal")
        .on(Event::default()
            .add_schedule(Schedule::new("41 5 * * *"))
            .workflow_dispatch(WorkflowDispatch::default()))
        .add_job("renew", renew_job())
}

fn renew_job() -> Job {
    Job::default()
        .name("Renew the signed extensions catalog")
        .cond(github().git_ref().eq("refs/heads/main"))
        .timeout_minutes(30u32)
        .runs_on(runners::Runner::Small.to_string())
        .permissions(
            Permissions::default()
                .contents(Level::Write)
                .pull_requests(Level::Write),
        )
        .add_step(steps::checkout(false, true).zizmor_ignore(
            ZizmorRule::Artipacked,
            "the renewal step pushes the renewed catalog to a branch",
        ))
        .add_step(steps::setup_rust_light())
        .add_step(renew())
        .add_step(expiry())
        .add_step(alert())
}

/// Renew when due and open or update the renewal pull request. Skips while
/// the secret is not configured: the expiry step reports that case.
fn renew() -> Step<Run> {
    Step::new("Renew and open a pull request")
        .run(format!(
            indoc::indoc! {r#"
                set -euo pipefail
                if [[ -z "$SIGNING_KEY" ]]; then
                  echo "::warning::EXTENSIONS_CATALOG_SIGNING_KEY is not configured; not renewing"
                  exit 0
                fi
                key_file="$RUNNER_TEMP/catalog-signing-key.json"
                trap 'rm -f "$key_file"' EXIT
                (umask 077 && printf '%s' "$SIGNING_KEY" > "$key_file")
                {cli} renew --signing-key-file "$key_file" --if-within-days 4
                rm -f "$key_file"
                if git diff --quiet -- extensions/index; then
                  exit 0
                fi
                branch=extensions/catalog-renewal
                git config user.name "github-actions[bot]"
                git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
                git switch -C "$branch"
                git add extensions/index
                git commit -m "chore(extensions): renew the signed catalog"
                git push --force origin "$branch"
                if [[ -z "$(gh pr list --head "$branch" --state open --json number --jq '.[].number')" ]]; then
                  gh pr create --base main --head "$branch" \
                    --title "chore(extensions): renew the signed catalog" \
                    --body "Renewed index.json and revocations.json with the production key. Merge and deploy document_storage_service before the old documents expire."
                fi
            "#},
            cli = CATALOG_CLI
        ))
        .shell("bash")
        .add_env(("SIGNING_KEY", vars::EXTENSIONS_CATALOG_SIGNING_KEY))
        .add_env(("GH_TOKEN", github().token()))
}

/// Fail when a document on `main` expires within 3 days.
fn expiry() -> Step<Run> {
    Step::new("Fail 3 days before the catalog on main expires")
        .run(format!(
            "set -euo pipefail\ngit switch --detach \"$GITHUB_SHA\"\n{CATALOG_CLI} expiry --within-days 3"
        ))
        .shell("bash")
}

fn alert() -> Step<Run> {
    steps::post_to_macro_alerts(
        "Post the failure to Macro Alerts",
        indoc::indoc! {r#"
            run_url="$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID"
            message="🚨 The extensions catalog on main expires within 3 days or could not be renewed. Merge the open catalog renewal pull request and deploy, or follow docs/runbooks/extensions-catalog-signing.md. $run_url"
        "#},
    )
    .if_condition(failure())
}
