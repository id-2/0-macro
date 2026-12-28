---
pr: 99
title: "fix(call): rename an imported call"
date: 2026-12-27
area: calls
paths:
  - "crates/comms/call/outbound/src/pg_call_repo/edit.rs"
  - "crates/comms/call/outbound/src/pg_call_repo/test.rs"
crates:
  - "call"
severity: user-facing
source: written
---

## Symptom

Renaming an imported call reported success, but the call kept its old name
after a reload.

## Root cause

`set_custom_name` updated `call_records` only. An imported call has no row
there: its name is `call_entities.title`, which the call page and the call list
already show. The update matched no row, and nothing checked the count.

## Fix

When no archived call matches, the name is written to `call_entities.title`,
for calls that were not held in the product. A later sync keeps the new name,
because it replaces a title only while that title equals the provider's.

A live call still has nowhere to store a name, so renaming one stays a no-op.

## How it was found

Code review of merged changes.

## Prevention

A test renames and clears an imported call through the repository and checks
that another imported call keeps its name.

## Prior art

- `ae070757f2`: taught the share update in the same file about imported calls,
  and left the rename next to it unchanged.
- `e381f02660`: made sync keep a title that a person edited.
- `3ea32d25e3`: the same gap when an imported call is shared by link.
