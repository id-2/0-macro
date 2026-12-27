---
pr: 43
title: "fix(agent-approvals): enforce expiry at decision time"
date: 2026-12-28
area: "agent-approvals"
crates:
  - "agent_approvals_outbound"
paths:
  - "Cargo.lock"
  - "crates/ai/teammates/agent_approvals/outbound/Cargo.toml"
  - "crates/ai/teammates/agent_approvals/outbound/src/postgres.rs"
  - "crates/ai/teammates/agent_approvals/outbound/src/postgres/test.rs"
  - ".sqlx/query-35f3a4a247ea54190cafb9e550ee22866f2b71633ab10b86bbf8535448988bd8.json"
  - ".sqlx/query-fd785aeace093c95169eade408c71958abbc336cbe22a4cb068dd7d71c33da1f.json"
severity: user-facing
source: written
---

# fix(agent-approvals): enforce expiry at decision time

[#43](https://github.com/rox-one/rox/pull/43).

## Symptom

The approval persistence deadline could differ from the documented deadline during concurrent operations.

## Root cause

The two persistence decisions evaluated expiry using a transaction timestamp rather than the time at which the row could be changed.

## Fix

Restrict the candidate by its primary key and eligibility, acquire the ordinary update-strength row lock, then check expiry against a single wall-clock sample. Use the same timestamp for the recorded answer or use. Preserve the existing status, danger, single-use and outbox guards.

## How it was found

Comparison of the independent approval state model with repository behavior on an isolated PostgreSQL instance.

## Prevention

Live database regressions cover expiry across a concurrent operation, separately for answering and using an approval. Check that the refused operation does not record an answer or use, and that no answer event is enqueued.

## Prior art

- `postmortems/2026/2026-12-22-pr227-recheck-a-queued-one-turn-options-sender-at-dispatch.md`: revalidate permissions at execution.
- `postmortems/2026/2026-12-24-pr276-settle-sponsored-model-calls-once.md`: exercise database timing and replay semantics on PostgreSQL.
- `postmortems/2026/2026-12-27-pr0-end-approved-reads-with-their-approval.md`: enforce time-bounded grants independently.
