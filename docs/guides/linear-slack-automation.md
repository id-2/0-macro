# Rox End-to-End Automation: Slack -> Linear + GitHub -> Worktree -> Evidence-Backed PR

This guide documents the autonomous intake, triage, execution, and release-tracking pipeline for `id-2/0-macro`.

## Architecture

```text
Slack #tasks (paginated conversations.history poller with SQLite watermark, optional Socket Mode)
  │
  ▼
DeepWiki MCP (https://mcp.deepwiki.com/mcp) + live HEAD repo analysis
  │
  ▼
Dual Issue Creation (Linear ASI / P-ASI-2 + GitHub id-2/0-macro)
  │  + SQLite WAL correlation store (anti-loop, single-worker lock)
  ▼
Hybrid Dispatch:
  ├── Real-time webhooks: https://hooks.rox.one/webhooks/{linear,github} (Cloudflare Tunnel)
  └── 15-min reconciliation: built-in poller + Claude Code `linear-triage` plugin
  │
  ▼
Isolated Linked Git Worktree (branch from Linear `gitBranchName` off `origin/main`)
  │
  ▼
Draft PR -> Scoped Verification + Privacy Guard + 5-Section Evidence Contract -> Ready PR
  │  (On failure/ambiguity: Draft PR + `needs-human` label + diagnostics; never auto-merges)
  ▼
Merge to `main` -> Linear commit-linking webhook + `linear-release` tracking
```

## Linear Integration Contracts Implemented

### Release boundary

The Python worker finishes at `in_review`. The `linear-release` workflow records
release metadata; it does not build or deploy the self-hosted frontend. The
explicit `rox_automation.release` CLI provides the version-pinned build,
publication, public verification, and rollback operations described in
[production-rox-one.md](production-rox-one.md#10-build-and-deploy).

No webhook or reconciler invokes this adapter automatically. Before connecting
it, the controller must prove one active dispatcher, a current authorized task
revision, a fenced claim, current independent review and CI evidence for its own
PR, and the actual merged SHA. The live target, access, snapshot, and public
verification must then pass. An absent capability leaves release blocked;
`published` is a filesystem result, not user-flow acceptance. Existing backlog,
foreign PRs, and a second scheduler are outside this adapter's scope.

- **Guide 01 (`01-create-issue-with-labels`):** Resolves team UUID via `team(id:)`, resolves workflow states by `state.type`, pre-resolves/creates label groups (`isGroup: true`, e.g., `Source` -> `source:slack` | `source:github` | `source:linear`) enforcing max 1 child per group before calling `issueCreate`.
- **Guide 02 (`02-update-issue`):** Non-destructive label updates always fetch existing `labels.nodes`, compute set union/difference, and submit the complete `labelIds` array.
- **Guide 03 (`03-webhooks`):** Verifies raw-body HMAC-SHA256 `Linear-Signature` with `hmac.compare_digest`, deduplicates durably by `webhookId` + `(id, updatedAt)`, and returns HTTP `200` on ignored/duplicate events.
- **Symphony / `plugins/linear-triage`:** Tracker-as-queue + fresh worktree per issue + Draft PR before verification + `needs-human` escalation on failure.

## Environment Variables (store strictly in root-only `0600` env file; never commit)

```bash
ROX_AUTO_HOST=127.0.0.1
ROX_AUTO_PORT=8790
ROX_AUTO_PUBLIC_URL=https://hooks.rox.one
ROX_APP_URL=https://app.rox.one
ROX_AUTO_DB_PATH=/opt/rox-stack/automation-state.db
ROX_AUTO_REPO_DIR=/opt/0-macro
ROX_AUTO_WORKTREE_DIR=/opt/rox-worktrees
GITHUB_REPO=id-2/0-macro
GITHUB_TOKEN=<github-token>
GITHUB_WEBHOOK_SECRET=<random-32-byte-hex>
GITHUB_ALLOWED_AUTHORS=id-2
LINEAR_API_KEY=<lin_api_key>
LINEAR_WEBHOOK_SECRET=<from-linear-webhookCreate>
LINEAR_TEAM_KEY=ASI
LINEAR_PROJECT_ID=9699e7e1-85cf-490b-971f-3e9b2ac8ecfe
LINEAR_READY_LABEL=ready-for-agent
LINEAR_NEEDS_HUMAN_LABEL=needs-human
SLACK_ROX_APP_TOKEN=<xapp-token>
SLACK_ROX_BOT_TOKEN=<xoxb-token>
SLACK_ROX_BOT_USER_ID=<bot-user-id>
SLACK_INTAKE_CHANNELS=<intake-channel-id>
SLACK_ALLOWED_USERS=<authorized-user-id>
SLACK_SOCKET_ENABLED=false
SLACK_POLL_ENABLED=true
SLACK_POLL_INTERVAL_SECONDS=10
DEEPWIKI_MCP_URL=https://mcp.deepwiki.com/mcp
MAX_CONCURRENT_ISSUES=2
PAUSE_AUTONOMOUS_DISPATCH=false
```

## Upstash status

The daemon can publish a queue summary to a dedicated Upstash Redis database.
Leave `ROX_AUTO_UPSTASH_INSTANCE` unset to keep this off. To enable a development
instance, add these entries to the daemon's private environment file.

```bash
ROX_AUTO_UPSTASH_INSTANCE=dev-1
ROX_AUTO_UPSTASH_REST_URL=https://example.upstash.io
ROX_AUTO_UPSTASH_REST_TOKEN=<write-token>
```

Use the database's HTTPS REST URL and a token with SET access to the status
key. Choose a non-sensitive instance name per daemon, unique within the database.
The key appears in diagnostic logs. Use 1–48
lowercase letters, digits, underscores or hyphens, starting with a letter or
digit. Invalid settings fail startup when enabled. The daemon consumes the
token before starting child processes. Keep it out of shell profiles, build
settings and repository files.

After restart, inspect these commands in the database console or through
the connected Redis integration with read access.

```redis
GET rox:automation:v1:dev-1
TTL rox:automation:v1:dev-1
```

One SET at startup and every minute replaces the seven fields `observed_at`
(Unix seconds), `paused`, `queued`, `active_workers`, `expired_leases`,
`needs_human`, and `in_review`. Expired leases count tasks still marked running
after their worker lease elapsed. These counts describe SQLite state. Check
external APIs separately. The TTL should be positive and at most 180 seconds. A missing
key means unknown status, never an empty queue. Check `automation.snapshot`
warnings and the local health endpoint. Failures wait until the next round.
To disable, remove the three entries and restart. The old key expires on its own.

## Operations & Kill-Switch

- **Pause autonomous execution immediately:** Set `PAUSE_AUTONOMOUS_DISPATCH=true` in the service env file and reload (`systemctl restart rox-automation`). Intake and correlation continue safely without spawning workers.
- **Health check:** `curl -sS https://hooks.rox.one/healthz`
- **Run unit & integration tests:**
  ```bash
  PYTHONPATH=tooling/rox-automation python3 -m unittest discover -s tooling/rox-automation/tests -v
  ```
