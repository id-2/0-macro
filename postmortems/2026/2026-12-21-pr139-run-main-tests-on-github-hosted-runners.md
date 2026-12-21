---
pr: 139
title: "fix(ci): run main tests on GitHub-hosted runners"
date: 2026-12-21
area: "ci"
crates:
  - "xtask_workflows"
paths:
  - ".github/workflows/cloud_storage_tests.yml"
  - ".github/workflows/main_tests.yml"
  - ".github/workflows/web-app-tests.yml"
  - "docs/development/ci.md"
  - "tooling/xtask/crates/xtask_workflows/checks.lock"
  - "tooling/xtask/crates/xtask_workflows/src/workflows.rs"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/github_hosted.rs"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/github_hosted/test.rs"
severity: internal
source: written
---

# fix(ci): run main tests on GitHub-hosted runners

[#139](https://github.com/id-2/0-macro/pull/139).

## Symptom

No `Main Tests` run ever finished: each waited in the queue until a newer push
replaced it. Changes merged with no workspace Rust, functional or browser suite
run on them.

## Root cause

Every job asked for a Namespace runner, and this repository has none. #88 moved
only the pull request checks.

## Fix

`Main Tests` and the two suites it calls render for GitHub-hosted runners. The
nextest job runs one thread per vCPU and may take six hours, since it compiles
the workspace without a cache.

## How it was found

Looking for the test run of a merged change and finding none.

## Prevention

`checks_and_main_tests_need_no_namespace_runner` fails when one of these
workflows asks for a Namespace runner. Nothing yet reports a run that never
starts.

## Prior art

- #88: run pull request checks on GitHub-hosted runners.
