//! Runs the pull request checks and `Main Tests` on GitHub-hosted runners.
//!
//! This repository has no Namespace runners, so a job with a Namespace label
//! waits for one until GitHub cancels it. [`github_hosted`] moves a workflow's
//! jobs to the matching GitHub-hosted machines and drops the steps that only
//! work on Namespace. The workflow modules stay as they are upstream.
//!
//! Only `PR CI`, `Main Tests`, the workflows they call and `PR Privacy Check`
//! go through it.
//! Deploys and releases keep their labels: moving them would start them.

use gh_workflow::{Job, JobKind, Run, RunsOn, Step, StepValue, Workflow};

use crate::workflows::runners;

#[cfg(test)]
mod test;

const CACHE_ACTION: &str = "namespacelabs/nscloud-cache-action";

/// Steps that maintain a Namespace cache volume or its remote sccache.
const NAMESPACE_STEPS: &[&str] = &[
    "Reuse the kept cargo target",
    "Seal the kept cargo target",
    "Configure Namespace remote sccache",
];

/// GitHub's machines have fewer cores and start without a warm volume, so a
/// moved job gets this many times its Namespace limit.
const TIMEOUT_FACTOR: u32 = 3;

/// GitHub ends a hosted job after six hours whatever its limit says.
const MAX_TIMEOUT_MINUTES: u32 = 360;

/// Marks the job that compiles and runs the workspace's nextest suite.
const NEXTEST_THREADS: &str = "NEXTEST_TEST_THREADS";

/// vCPUs of GitHub's standard Linux machine on a public repository.
const GITHUB_LINUX_CPUS: &str = "4";

/// Move every Namespace job of `workflow` to a GitHub-hosted runner.
pub fn github_hosted(mut workflow: Workflow) -> Workflow {
    for job in workflow.jobs.iter_mut().flat_map(|jobs| jobs.values_mut()) {
        if let JobKind::Run(job) = job {
            move_job(job);
        }
    }
    workflow
}

fn move_job(job: &mut Job) {
    let Some(hosted) = job
        .runs_on
        .as_ref()
        .and_then(|label| label.0.as_str())
        .and_then(hosted_label)
    else {
        return;
    };
    job.runs_on = Some(RunsOn(hosted.into()));
    job.timeout_minutes = job
        .timeout_minutes
        .map(|minutes| (minutes * TIMEOUT_FACTOR).min(MAX_TIMEOUT_MINUTES));
    // One test thread per vCPU, as on Namespace. The job also compiles the whole
    // workspace without a cache, so its limit is the longest GitHub allows.
    if let Some(threads) = job
        .env
        .as_mut()
        .and_then(|env| env.0.get_mut(NEXTEST_THREADS))
    {
        *threads = GITHUB_LINUX_CPUS.into();
        job.timeout_minutes = Some(MAX_TIMEOUT_MINUTES);
    }
    job.steps = job
        .steps
        .take()
        .map(|steps| steps.into_iter().filter_map(hosted_step).collect());
}

/// The GitHub-hosted runner for a Namespace label, or `None` for any other.
fn hosted_label(label: &str) -> Option<&'static str> {
    if label.starts_with("namespace-profile-linux-") {
        Some(runners::GITHUB_LINUX)
    } else if label.starts_with("nscloud-macos-") {
        Some("macos-15")
    } else if label.starts_with("nscloud-windows-") {
        Some("windows-2022")
    } else {
        None
    }
}

/// The step as it runs on a GitHub-hosted machine, or `None` when it only
/// works on Namespace.
fn hosted_step(step: StepValue) -> Option<StepValue> {
    if step
        .name
        .as_deref()
        .is_some_and(|name| NAMESPACE_STEPS.contains(&name))
    {
        return None;
    }
    let mounts_cache = step
        .uses
        .as_ref()
        .is_some_and(|uses| uses.to_string().starts_with(CACHE_ACTION));
    if !mounts_cache {
        return Some(step);
    }
    // The volume also gave the job its disk space.
    step.if_condition
        .is_none()
        .then(|| free_disk_space().into())
}

/// Remove the toolchains in GitHub's Linux image that no check uses. The Nix
/// store and a cargo `target` do not fit beside them.
fn free_disk_space() -> Step<Run> {
    Step::new("Free disk space").run(
        "sudo rm -rf /usr/local/lib/android /usr/share/dotnet /opt/ghc /usr/local/.ghcup /opt/hostedtoolcache/CodeQL\ndf -h /",
    )
}
