---
pr: 33
title: "fix(accounts): stop a closed account's routines and finish its cleanup"
date: 2026-12-27
area: "accounts"
crates:
  - "authentication_service"
  - "scheduled_action_outbound"
paths:
  - "crates/ai/routines/scheduled_action/outbound/src/pg_scheduled_action_repo.rs"
  - "crates/ai/routines/scheduled_action/outbound/src/pg_event_run_repo.rs"
  - "crates/ai/routines/scheduled_action/outbound/src/pg_waiting_runs.rs"
  - "services/authentication_service/src/service/user/closure_work.rs"
  - "services/authentication_service/src/api/user/delete_user.rs"
  - "services/authentication_service/src/server.rs"
severity: user-facing
source: written
---

# fix(accounts): stop a closed account's routines and finish its cleanup

## Symptom

A routine could start for an account that was already closed. If revoking keys
or deleting routines or agent sessions failed, or the service restarted in
between, whatever was left stayed for good.

## Root cause

Closing commits first and the cleanup follows over HTTP. The scheduler never
looked at the account, so until the routines were deleted it could claim them.
A failed cleanup step was only logged: no record of it was kept, and the person
could not sign in to try again.

## Fix

The queries that claim a scheduled, event or waiting run skip owners whose
account is closed, so nothing starts once the closure commits. Each cleanup step
leaves a receipt for that closure. A sweep repeats the steps without a
successful one, and holds the closure during each step, so a restore can't land
in the middle of a deletion.

Not covered: a run claimed before the closure may finish. Accounts closed before
this fix are not swept, since that would delete data nobody has looked at; the
runbook says how to list and mark them.

## How it was found

Code review of the release candidate, then failing tests on it.

## Prevention

Tests claim each kind of run for a closed account, and fail each cleanup step
and check that only it is repeated, that older closures are left alone, and that
a restore waits for a running step.

## Prior art

- 2026-12-25-pr286: the closure was put before the cleanup. Its postmortem
  already said that nothing repeats a failed step.
- #13873 (upstream): a failed cleanup step was ignored while its owner was
  removed anyway.
