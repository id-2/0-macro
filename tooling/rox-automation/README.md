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
