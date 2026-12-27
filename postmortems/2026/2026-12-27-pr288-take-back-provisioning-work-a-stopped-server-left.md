---
pr: 288
title: "fix(provisioning): take back work a stopped server left unfinished"
date: 2026-12-27
area: accounts
crates:
  - "authentication_service"
  - "rox_db_client"
paths:
  - "services/authentication_service/src/service/provisioning.rs"
  - "services/authentication_service/src/service/owner_membership/workspace.rs"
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
already stuck are picked up the same way. A partial index keeps that lookup
cheap. So that an expired lease really means a lost worker, each provider call
is limited to two minutes, a lease lasts five, and it counts from its own claim.
A result now belongs to the attempt that produced it: once another worker has
claimed the operation, the earlier result is ignored. Archiving a team also
revokes the operations a worker had claimed, which would otherwise come back.

Not covered: a starter channel whose worker stopped right after creating it
stays without its welcome message. An operation that crashes the server every
time is retried every five minutes with no limit.

## How it was found

Code review of the merged provisioning change.

## Prevention

One test runs the lost-worker sequence against both stores, and another
recovers a stranded mailbox through a whole tick. A state that a worker can leave only by finishing needs a query
that reads its lease.

## Prior art

- #11573 (upstream): unfinished mail claims had to be counted and abandoned.
- #11592 (upstream): the same for a projection outbox.
- #6163 (upstream): wedged calendar backfills needed a reaper.
