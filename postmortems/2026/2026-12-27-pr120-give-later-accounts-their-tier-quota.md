---
pr: 120
title: "fix(owner): give later accounts their tier quota"
date: 2026-12-27
area: accounts
paths:
  - "services/authentication_service/src/service/owner_supply_sync.rs"
crates:
  - "authentication_service"
severity: user-facing
source: written
---

## Symptom

The owner console showed a tier quota for every account of the tier. An account
that signed up after the preset was saved, or moved onto that tier later, never
had this quota sent to the model gateway.

## Root cause

`owner_supply_allocation_outbox` holds one row per account and pool to send.
Rows were created by a one-time seed and by triggers on allocations, boosts and
presets. A new account or a tier change writes to none of these tables. The
periodic refresh follows tier changes, but only for rows that already exist.

## Fix

The sync worker now walks all accounts, 200 per second, and adds the missing
rows for accounts whose tier has a preset. After the last page it waits a
minute. Existing rows are left alone, so their versions do not change.

Pages are small because one statement over 200,000 accounts took 4 seconds and
would have queued up to a million rows ahead of an owner's next change. While
100 or more unsent rows are due, no page is added. A page takes about 5 ms with
200,000 accounts and a million queue rows on a local database.

## How it was found

Code review of merged changes.

## Prevention

Tests cover an account that joins a tier after its preset, a sweep of more than
one page, and a sweep that waits for the backlog.

## Prior art

- `8f2eeb4544`: added the queue, its triggers and the one-time seed.
- `2026-12-27-pr288-take-back-provisioning-work-a-stopped-server-left.md` and
  `2026-12-12-pr1131-index-documents-whose-first-index-never-landed.md`: when
  only events create work, a missed row is never visited again.
