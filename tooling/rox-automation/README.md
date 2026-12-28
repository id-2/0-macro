# `rox-automation`

Zero-dependency Python 3.12 orchestrator for **Slack -> DeepWiki + Repo Context -> Linear + GitHub Issues -> Isolated Worktree Worker -> Evidence-Backed PR**.

## Quick Commands

```bash
# Run full automated test suite
PYTHONPATH=tooling/rox-automation python3 -m unittest discover -s tooling/rox-automation/tests -v

# Start daemon (reads env vars documented in docs/guides/linear-slack-automation.md)
PYTHONPATH=tooling/rox-automation python3 -m rox_automation.server
```

For optional remote queue counts, see [Upstash status](../../docs/guides/linear-slack-automation.md#upstash-status).
SQLite owns dispatch and deduplication. A Redis outage only makes the snapshot expire.

See [docs/guides/linear-slack-automation.md](../../docs/guides/linear-slack-automation.md) for architecture, Linear API contracts (Guides 01-03 + `linear-triage`), environment variables, and operations runbook.

## Multi-turn worktree agent runner

Set `WORKER_CMD` to `tooling/rox-automation/scripts/run-agent-worker.sh` to delegate isolated worktree execution to a multi-turn coding agent CLI instead of the single-turn JSON completion fallback:

```bash
WORKER_CMD=tooling/rox-automation/scripts/run-agent-worker.sh
ROX_WORKER_AGENT_CLI=codex
```

`run-agent-worker.sh` consumes the worker contract (`WORKTREE_DIR`, `TASK_SPEC_FILE`, `RESULTS_JSON_PATH`, `LINEAR_IDENTIFIER`, `GITHUB_ISSUE_NUMBER`, `BRANCH_NAME`), invokes `ROX_WORKER_AGENT_CLI` inside `WORKTREE_DIR` (`codex` non-interactive `exec --full-auto` by default, or a custom command template supporting `{task_spec_file}`, `{prompt_file}`, `{worktree_dir}`, and `{results_json_path}`), verifies `git status --porcelain` is non-empty, runs `bash scripts/check-old-brand.sh` and `python3 tooling/pii/scan.py --skip-gitleaks --changed` when present, and writes `{"summary": "..."}` to `RESULTS_JSON_PATH`. Before committing or opening a PR, `WorktreeWorker` also rejects any patch path outside valid repository top-level directories or tracked root files and escalates violations to `needs-human`.

## Optional repository map

Follow the [definition index setup](../definition_index/README.md#give-a-worker-the-local-map)
on a trusted checkout. Set `ROX_DEFINITION_CONTEXT` to its owner-only contexts
directory in the automation service. Both the external agent specification and
built-in patch prompt get a bounded list of matching definitions, callers and
dependencies. Maps require the same Git tree and clean tracked files. Rebuild
after updating the checkout. The service continues without the map when absent.

## Self-hosted frontend release adapter

`PYTHONPATH=tooling/rox-automation python3 -m rox_automation.release --help` exposes explicit `build`, `inspect`,
`publish`, `verify`, and `rollback` operations. They use one local JSON target
configuration and a clean detached source checkout. The build strips inherited
runtime credentials, uses the locked Nix environment without its shell hook,
and records the exact source and artifact identity. Publication preserves a
verified snapshot and existing assets, switches the index last, and rejects
stale or conflicting retries. Verification checks public bytes and MIME types.

The adapter does not schedule work, approve a PR, merge it or grant server access.
The daemon's optional [review sequence](../../docs/guides/linear-slack-automation.md#review-merge-release-next-task)
performs the admission checks and invokes it. Both remain inactive until the
target and executor have been configured and accepted.
See the [production release contract](../../docs/guides/production-rox-one.md#10-build-and-deploy)
for configuration, resource requirements, and recovery.
