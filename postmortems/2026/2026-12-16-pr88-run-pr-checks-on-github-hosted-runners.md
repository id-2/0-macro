---
pr: 88
title: "fix(ci): run pull request checks on GitHub-hosted runners"
date: 2026-12-16
area: "ci"
crates:
  - "xtask_workflows"
  - "gh_workflow"
paths:
  - "tooling/xtask/crates/xtask_workflows/src/workflows.rs"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/github_hosted.rs"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/pr_ci.rs"
  - "postmortems/2026/2026-12-16-pr88-run-pr-checks-on-github-hosted-runners.md"
severity: internal
source: written
---

# fix(ci): run pull request checks on GitHub-hosted runners

[#88](https://github.com/id-2/0-macro/pull/88).

## Symptom

Adding `run-ci` to a pull request ended in `startup_failure` with no jobs, so
pull requests merged without checks. `PR Privacy Check` stayed queued.

## Root cause

The Web App call in `PR CI` had no `permissions`, so its jobs could have only the
default token's. Two of them ask for pull request and status access, and GitHub
then refuses the whole run. Behind that, every job asked for a Namespace runner,
and this repository has none.

## Fix

The call grants what its jobs ask for. The pull request checks are rendered for
GitHub-hosted runners, without the Namespace cache steps. The generator leaves
the hand-written and manual-only workflows as committed, so it runs again and
does not restore deploy triggers.

## How it was found

Two pull requests showed the same `startup_failure`. The run's page names the
permissions.

## Prevention

`every_call_grants_what_its_jobs_ask_for`,
`pull_request_checks_need_no_namespace_runner` and
`manual_workflows_start_by_hand_or_by_call` fail on each of the three causes.

## Prior art

None found.
