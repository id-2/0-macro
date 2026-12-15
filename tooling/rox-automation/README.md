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

See [docs/guides/linear-slack-automation.md](../../docs/guides/linear-slack-automation.md) for architecture, Linear API contracts (Guides 01–03 + `linear-triage`), environment variables, and operations runbook.

## Self-hosted frontend release adapter

`PYTHONPATH=tooling/rox-automation python3 -m rox_automation.release --help` exposes explicit `build`, `inspect`,
`publish`, `verify`, and `rollback` operations. They use one local JSON target
configuration and a clean detached source checkout. The build strips inherited
runtime credentials, uses the locked Nix environment without its shell hook,
and records the exact source and artifact identity. Publication preserves a
verified snapshot and existing assets, switches the index last, and rejects
stale or conflicting retries. Verification checks public bytes and MIME types.

The adapter does not schedule work, approve a PR, merge it, grant server access,
or connect the daemon's `in_review` state to a deployment. An authorized
controller must perform those admission checks before invoking it. It remains
inactive until the target and executor have been configured and accepted.
See the [production release contract](../../docs/guides/production-rox-one.md#10-build-and-deploy)
for configuration, resource requirements, and recovery.
