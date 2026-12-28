---
pr: 286
title: "fix(auth): close the account before deleting its routines and sessions"
date: 2026-12-25
area: accounts
crates:
  - "authentication_service"
paths:
  - "services/authentication_service/src/api/user/delete_user.rs"
  - "services/authentication_service/src/api/webhooks/user/delete_user_webhook.rs"
  - "services/authentication_service/src/outbound/user_deletion.rs"
  - "services/authentication_service/src/service/user/delete_user.rs"
severity: user-facing
source: written
---

## Symptom

When a person deleted their account and the closure could not be recorded, the
request failed and the account stayed open, but all of its routines and agent
sessions were already gone.

## Root cause

The handler deleted scheduled actions and agent sessions first, and only then
looked up the lifecycle account and recorded the closure. Either later step
could fail. The FusionAuth delete webhook already did it the other way round.

## Fix

The closure is recorded first. Stopping work now takes the recorded closure as
an argument, so it can't be called for an account that stayed open. A closed
account can't sign in to retry, so inference keys are revoked right after the
closure, before the slow deletions, and the steps run in a task that a dropped
connection doesn't cancel. The deletion call no longer logs the profile id.

Not covered: if the harness refuses a deletion or the process stops midway, the
error is logged but nothing repeats it. No job runs due erasures yet.

## How it was found

Code review of the merged account closure change.

## Prevention

`stop_closed_account_work` needs a `ClosedAccount`. Deletion that cannot be
undone goes after the durable state change that justifies it.

## Prior art

- #13873 (upstream): a failed cleanup step was ignored while its owner was
  removed anyway.
- #14896 (upstream): account deletion that failed halfway left people stranded.
