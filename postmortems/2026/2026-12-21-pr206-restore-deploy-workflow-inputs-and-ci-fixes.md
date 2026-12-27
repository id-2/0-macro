---
pr: 206
title: "fix(ci): restore deploy workflow inputs, starter-agent/monitoring tests, and Cloud Build Vitest cap"
date: 2026-12-21
area: "ci"
crates:
  - "xtask_workflows"
  - "starter-agent"
  - "monitoring"
  - "cloudbuild"
paths:
  - ".github/workflows/cancel_stuck_cloud_storage_deploys.yml"
  - ".github/workflows/cargo_workspace_dependency_check.yml"
  - ".github/workflows/deploy-observability.yml"
  - ".github/workflows/deploy-pulumi-stack.yml"
  - ".github/workflows/deploy-service-generic.yml"
  - ".github/workflows/deploy_fusionauth_instance.yml"
  - "infra/stacks/monitoring/routing.test.ts"
  - "packages/starter-agent/test/mailbox.test.ts"
  - "packages/starter-agent/test/subprocess.test.ts"
  - "postmortems/2026/2026-12-21-pr206-restore-deploy-workflow-inputs-and-ci-fixes.md"
  - "tooling/cloudbuild/pr_ci.py"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/cargo_workspace_dependency_check.rs"
severity: ci
source: written
---

# fix(ci): restore deploy workflow inputs, starter-agent/monitoring tests, and Cloud Build Vitest cap

[#206](https://github.com/id-2/0-macro/pull/206).

## Symptom

Five manual deploy workflows had empty `workflow_dispatch: {}` blocks instead of their required inputs, `starter-agent` and `monitoring` tests failed after the rebrand, `cargo-workspace-dependency-checker` failed when compiling through `sccache` in a cold container, and Cloud Build `act` runs could exhaust the shared 32 GB memory running one Vitest worker per core.

## Root cause

- Earlier trigger neutralization stripped existing `workflow_dispatch` inputs from five manual deploy workflows.
- `packages/starter-agent/test/mailbox.test.ts` and `packages/starter-agent/test/subprocess.test.ts` still referenced the legacy package name and environment variables instead of `@rox-one/teammate`, `ROX_GATEWAY`, and `ROX_API_KEY`.
- `infra/stacks/monitoring/routing.test.ts` kept `outlook-*`, `redis-*`, and `routine-suggestions-failures` ordered after `roxdb-*` following the database monitor rename.
- `install_checker()` in `cargo_workspace_dependency_check.rs` invoked `cargo install` without clearing `RUSTC_WRAPPER`, causing `sccache` failures in a cold container with nothing to reuse.
- `act()` in `tooling/cloudbuild/pr_ci.py` did not cap `VITEST_MAX_WORKERS` on the shared 32 GB Cloud Build host.

## Fix

- Restored `workflow_dispatch.inputs` in `.github/workflows/cancel_stuck_cloud_storage_deploys.yml`, `.github/workflows/deploy-observability.yml`, `.github/workflows/deploy-pulumi-stack.yml`, `.github/workflows/deploy-service-generic.yml`, and `.github/workflows/deploy_fusionauth_instance.yml`.
- Updated `packages/starter-agent/test/mailbox.test.ts` and `packages/starter-agent/test/subprocess.test.ts` to use `@rox-one/teammate`, `ROX_GATEWAY`, and `ROX_API_KEY`.
- Re-sorted `outlook-*`, `redis-*`, and `routine-suggestions-failures` ahead of `roxdb-*` in `infra/stacks/monitoring/routing.test.ts`.
- Set `RUSTC_WRAPPER=` on `cargo install cargo-workspace-dependency-checker@1.0.1` in `tooling/xtask/crates/xtask_workflows/src/workflows/cargo_workspace_dependency_check.rs` and `.github/workflows/cargo_workspace_dependency_check.yml`.
- Added `--env VITEST_MAX_WORKERS=6` inside `act()` in `tooling/cloudbuild/pr_ci.py`.

## How it was found

Porting the remaining CI and test fixes from the original `fix/pr-ci-failures` branch onto current `origin/main` and verifying the affected test suites and workflow definitions.

## Prevention

- `packages/starter-agent/test/mailbox.test.ts`, `packages/starter-agent/test/subprocess.test.ts`, and `infra/stacks/monitoring/routing.test.ts` verify the renamed package, environment variables, and monitor sort order.
- `test_disabled_workflow_keeps_manual_dispatch_inputs` in `tooling/rox_rebrand/test_rebrand.py` prevents the rebrand trigger neutralizer from dropping `workflow_dispatch` inputs again.
- No standalone unit test was added for `RUSTC_WRAPPER=` or `VITEST_MAX_WORKERS=6` because both are single-line runner invocation settings exercised directly by CI and Cloud Build.

## Prior art

- `2026-12-21-pr148-keep-manual-dispatch-inputs-when-neutralizing-workflow-triggers.md`: fixed the rebrand trigger neutralizer to preserve existing `workflow_dispatch` inputs on disabled workflows.
- `2026-12-21-pr139-run-main-tests-on-github-hosted-runners.md`: moved `Main Tests` workflows off Namespace runners onto GitHub-hosted runners.
