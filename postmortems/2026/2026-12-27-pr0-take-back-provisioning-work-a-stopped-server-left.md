---
pr: 0
title: "fix(provisioning): take back work a stopped server left unfinished"
date: 2026-12-27
area: accounts
crates: [authentication_service, rox_db_client]
paths:
  - services/authentication_service/src/service/provisioning.rs
severity: user-facing
source: written
---

## Symptom

If the server stopped while creating an account's mailbox, calendar, inference
key, shared folder or starter content, that resource was never created. The
retry button on the account page did not help either.

## Root cause

A worker claims an operation by moving it to `processing` with a lease, but
nothing read the lease again. The claim query takes only `pending` and
`retryable` rows, and the manual retry resets only `retryable`, `blocked` and
`unknown`. A deploy, crash or lost database connection between the claim and
its result left the row in `processing` for good.

Leases were also counted from the start of a tick that can run 16 rounds, so in
a long tick a lease could be over before its operation was claimed.

## Fix

Each tick first returns operations with an expired lease to `retryable`; rows
already stuck are picked up the same way. Every provisioner looks up what an
earlier attempt created before creating it. Leases count from the round that
takes them and last five minutes, longer than a round's provider timeouts. A
worker that outlives its lease can't undo `ready`. A partial index keeps the
lookup cheap.

## How it was found

Code review of the merged provisioning change.

## Prevention

One test runs the lost-worker sequence against both the in-memory and the
Postgres store. A state that a worker can leave only by finishing needs a query
that reads its lease.

## Prior art

- #11573 (upstream): unfinished mail claims had to be counted and abandoned.
- #11592 (upstream): the same for a projection outbox.
- #6163 (upstream): wedged calendar backfills needed a reaper.
