---
pr: 99
title: "fix(call): share an imported call by link"
date: 2026-12-27
area: calls
crates:
  - "call_outbound"
paths:
  - "crates/comms/call/outbound/src/pg_call_repo.rs"
  - "crates/comms/call/outbound/src/pg_call_repo/test.rs"
severity: user-facing
source: written
---

## Symptom

Turning on the public link of an imported call failed with a server error. The
link of a call held in the product worked.

## Root cause

Before a link is changed, `patch_call_record` reads its current state for the
audit log. It looked for the call in `calls` and `call_records` only. An
imported call has its row in `call_entities`, so the query returned no row and
`fetch_one` turned that into an error. The write after it already handled
imported calls.

## Fix

The read also looks in `call_entities`, for calls that were not held in the
product. The condition is the one the write uses, so a native call still has
one row. The lock on the share permission is unchanged.

## How it was found

`creator_shares_an_imported_call_with_the_team_and_a_link` failed once the test
build of the crate was repaired. The build had been broken, so nobody saw it.

## Prevention

The same test now runs. The seed tool reads links through a query with the same
gap in `rox_db_client/src/share_permission/get.rs`; it never shares an imported
call.

## Prior art

- `ae070757f2`: taught the write about imported calls.
- `770e0bf093`: added the audit read with two of the three tables.
- `24a6962cc6`: the same gap when a link is opened.
