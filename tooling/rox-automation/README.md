# `rox-automation`

Zero-dependency Python 3.12 orchestrator for **Slack -> DeepWiki + Repo Context -> Linear + GitHub Issues -> Isolated Worktree Worker -> Evidence-Backed PR**.

## Quick Commands

```bash
# Run full automated test suite
python3 -m unittest discover -s tooling/rox-automation/tests -v

# Start daemon (reads env vars documented in docs/guides/linear-slack-automation.md)
PYTHONPATH=tooling/rox-automation python3 -m rox_automation.server
```

See [docs/guides/linear-slack-automation.md](../../docs/guides/linear-slack-automation.md) for architecture, Linear API contracts (Guides 01–03 + `linear-triage`), environment variables, and operations runbook.

Verified end-to-end via Slack/Linear/GitHub -> Isolated Worktree -> Evidence PR pipeline.
