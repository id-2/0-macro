---
pr: 148
title: "fix(rebrand): keep manual dispatch inputs when neutralizing workflow triggers"
date: 2026-12-21
area: "rebrand"
crates:
  - "rox_rebrand"
paths:
  - ".github/workflows/deploy_all_services.yml"
  - ".github/workflows/deploy_mcp_chatgpt_worker.yml"
  - ".github/workflows/deploy_sync_service.yml"
  - ".github/workflows/deploy_web_app.yml"
  - ".github/workflows/export-datadog-observability.yml"
  - "docs/plans/2026-12-20-feat-owner-supply-pools-and-quota-matrix-plan.md"
  - "postmortems/2026/2026-12-21-pr148-keep-manual-dispatch-inputs-when-neutralizing-workflow-triggers.md"
  - "tooling/rox_rebrand/apply.py"
  - "tooling/rox_rebrand/test_rebrand.py"
severity: internal
source: written
---

# fix(rebrand): keep manual dispatch inputs when neutralizing workflow triggers

[#148](https://github.com/id-2/0-macro/pull/148).

## Symptom

`apply.py --check` failed on `main`. Running the engine to fix it rewrote the
email end-to-end workflows so that their manual trigger lost the `known_bugs`
input, while their jobs still read `inputs.known_bugs`.

## Root cause

The trigger neutralizer for disabled workflows replaced the whole `on:` block
with `workflow_dispatch: {}`, discarding a dispatch block and its inputs that
already existed.

## Fix

The neutralizer keeps an existing `workflow_dispatch` block verbatim and drops
only the automatic events; it still writes `workflow_dispatch: {}` when none
exists. Drifted generated workflow files were re-projected through the engine.

## How it was found

A repository-wide `apply.py --check` run while auditing `main`, then reading the
diff the engine produced.

## Prevention

`test_disabled_workflow_keeps_manual_dispatch_inputs` in
`tooling/rox_rebrand/test_rebrand.py`; it fails on the old engine.

## Prior art

- `2026-12-14-pr62-guarded-self-hosted-frontend-releases.md`: the same engine
  rewrote files it should have preserved (Cargo identities).
