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
Merge to `main` -> optional gated release (off by default) -> Linear commit-linking webhook + `linear-release` tracking
```

## Linear Integration Contracts Implemented

- **Guide 01 (`01-create-issue-with-labels`):** Resolves team UUID via `team(id:)`, resolves workflow states by `state.type`, pre-resolves/creates label groups (`isGroup: true`, e.g., `Source` -> `source:slack` | `source:github` | `source:linear`) enforcing max 1 child per group before calling `issueCreate`.
- **Guide 02 (`02-update-issue`):** Non-destructive label updates always fetch existing `labels.nodes`, compute set union/difference, and submit the complete `labelIds` array.
- **Guide 03 (`03-webhooks`):** Verifies raw-body HMAC-SHA256 `Linear-Signature` with `hmac.compare_digest`, deduplicates durably by `webhookId` + `(id, updatedAt)`, and returns HTTP `200` on ignored/duplicate events.
- **Symphony / `plugins/linear-triage`:** Tracker-as-queue + fresh worktree per issue + Draft PR before verification + `needs-human` escalation on failure.

### Release boundary

The Python worker finishes at `in_review`, or at `linear_sync_required` for a Linear task. The `linear-release` workflow records
release metadata; it does not build or deploy the self-hosted frontend. The
explicit `rox_automation.release` CLI provides the version-pinned build,
publication, public verification, and rollback operations described in
[production-rox-one.md](production-rox-one.md#10-build-and-deploy).

By default no webhook or reconciler invokes this adapter. The
[review sequence](#review-merge-release-next-task) below connects it, and stays
off until an operator enables it. An absent capability leaves release blocked;
`published` is a filesystem result, not user-flow acceptance. Existing backlog,
foreign PRs, and a second scheduler are outside this adapter's scope.

### Review gate

`rox_automation.review_gate` reads one PR from GitHub and prints a receipt: the
exact head SHA, each required check with its result and completion time, whose
approval counts, and every blocker. It exits 0 only when there is no blocker.

```bash
GITHUB_TOKEN=<read-token> PYTHONPATH=tooling/rox-automation \
  python3 -m rox_automation.review_gate --pr <number> --head <full-sha> --reviewer <login>
```

All of these must hold on the current head:

- The newest `CI gate` commit status is `success` and was set by GitHub Actions.
  A job that is also named `CI gate` does not count.
- The newest `PR Privacy Check` run completed with `success`.
- A listed reviewer other than the author approved this head, and nobody with
  write access has an open change request.
- The PR is ready, targets `main` from this repository, and is open or merged.
- The PR has no `needs-human` label.

A missing, queued, skipped, cancelled or failed check blocks, and so does an
unreadable answer, or a push or text edit during the read. A text edit just
before the read can still pass until GitHub lists the check run it started. For a
merged PR only evidence from before the merge can pass it; a privacy run that
started later blocks unless it succeeds. Check runs belong to a commit, so a
second PR with the same head shares them. GitHub itself does not enforce this
gate unless the `main` ruleset requires the checks. A PR that edits `.github/`
can change what its own checks run, so its reviewer must read those files. The
gate does not notice a reviewer who pushed to the branch and then approved it.

### Review, merge, release, next task

With `ROX_REVIEW_SEQUENCE=true` the daemon runs one task at a time:

1. Before the worker's first remote write, the task takes the only open review
   step. No other task starts while a step is open.
2. When the gate passes, the step becomes `accepted`. A new push, a change
   request or a `needs-human` label on the PR, its GitHub issue or its Linear
   issue withdraws that. So does cancelling the Linear issue or removing its
   ready label. For a task that came from GitHub, so does removing that issue's
   ready label, or closing it before the merge. An edit to the task text does
   not: the reviewer approves the code, not the task. A person merges the PR;
   the daemon never does.
3. After the merge the gate is read again for the merged head. The merge SHA is
   claimed in SQLite, then `ROX_RELEASE_CMD` starts once.
4. A verified release closes the step and starts one next task. A task marked
   `linear_sync_required` keeps that mark: a person still updates Linear.

Webhooks only say that something changed; the verdict always comes from GitHub,
so a duplicate delivery does nothing. The reconciler repeats the read every
`RECONCILE_INTERVAL_SECONDS` in case a delivery was lost. Subscribe the GitHub
webhook to pull requests, pull request reviews, statuses and check runs.

`ROX_RELEASE_CMD` runs without a shell and without the daemon's credentials. It
receives `ROX_RELEASE_SHA` (the merge SHA), `ROX_RELEASE_HEAD_SHA` and
`ROX_RELEASE_PR`. It must build, publish and verify that SHA, and print the
`rox_automation.release verify` result as its last line. Any other exit code,
phase or served SHA is a failed release. A merge can wait behind a hold while
someone releases a newer version by hand, so the command must also refuse a SHA
that does not contain the version now being served.

A failed or interrupted release, an unconfirmed publication, and a PR closed
without a merge all hold the queue. A release is never repeated for the same
merge SHA. `GET /healthz` shows the open step in `review_step`. Reopening the PR
resumes it. After resolving anything else by hand, let the next task start:

```bash
export PYTHONPATH=tooling/rox-automation ROX_AUTO_DB_PATH=/opt/rox-stack/automation-state.db
python3 -m rox_automation.review_queue status
python3 -m rox_automation.review_queue dismiss --task <canonical_key> --reason "<why>"
```

`dismiss` is refused while a release command still runs, even after a daemon
restart. Before enabling the sequence, finish the PRs that are already in review:
only changes published while it is on hold the queue or get released.

GitHub does not let an author approve their own PR. The account behind
`GITHUB_TOKEN` must therefore differ from every login in `GITHUB_REVIEWERS`.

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
# Optional review sequence; true requires the next two values
ROX_REVIEW_SEQUENCE=false
GITHUB_REVIEWERS=<comma-separated-logins>
ROX_RELEASE_CMD=<command-that-builds-publishes-and-verifies>
ROX_RELEASE_TIMEOUT_SECONDS=14400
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
