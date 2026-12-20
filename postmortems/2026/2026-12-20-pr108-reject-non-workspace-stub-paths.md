---
pr: 108
title: "fix(rox-automation): reject non-workspace stub paths and add multi-turn worker runner"
date: 2026-12-20
area: "rox-automation"
crates:
  - "rox-automation"
paths:
  - "postmortems/2026/2026-12-20-pr108-reject-non-workspace-stub-paths.md"
  - "tooling/rox-automation/README.md"
  - "tooling/rox-automation/rox_automation/worker.py"
  - "tooling/rox-automation/scripts/run-agent-worker.sh"
  - "tooling/rox-automation/tests/test_worker.py"
severity: internal
source: written
---

# fix(rox-automation): reject non-workspace stub paths and add multi-turn worker runner

Pull request #108.

## Symptom

Autonomous task execution could open pull requests creating hallucinated top-level files such as `src/rox/*.py` outside the real repository layout (as occurred in PR #70) without running repository brand or PII checks first.

## Root cause

When `WORKER_CMD` was unset, `WorktreeWorker._run_llm_patch_worker` wrote arbitrary relative paths returned by a single-turn JSON completion without validating that target paths belonged to valid workspace top-level directories or already-tracked root files, and `_run_verification_commands` did not automatically append `scripts/check-old-brand.sh` or `tooling/pii/scan.py`. In addition, no turnkey `WORKER_CMD` script shipped in `tooling/rox-automation/scripts/` to delegate isolated worktree runs to a multi-turn coding agent CLI.

## Fix

Added `_validate_workspace_patch_paths` in `tooling/rox-automation/rox_automation/worker.py` to enforce allowed top-level directories and already-tracked root files before writing or committing edits, automatically appended repository brand and PII checks during worker verification while blocking commits on guardrail failures, and added `tooling/rox-automation/scripts/run-agent-worker.sh` for configurable `ROX_WORKER_AGENT_CLI` execution.

## How it was found

Post-incident audit of autonomous stub PR #70 and code review of `tooling/rox-automation/rox_automation/worker.py`.

## Prevention

`WorkspacePatchPathGuardTests` and `AgentWorkerRunnerScriptTests` in `tooling/rox-automation/tests/test_worker.py` verify rejection of `src/rox/*.py` and path traversal, `needs-human` escalation with zero bogus PR creation, automatic brand and PII guardrail enforcement, and `run-agent-worker.sh` execution.

## Prior art

None found.
