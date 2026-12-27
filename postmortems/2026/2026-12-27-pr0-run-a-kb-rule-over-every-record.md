---
pr: 0
title: "fix(kb): run a rule over every record"
date: 2026-12-27
area: "kb"
crates:
  - "kb_outbound"
paths:
  - "crates/documents/kb/outbound/src/pg_kb_repo/smart_rules.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/tags.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/test.rs"
severity: user-facing
source: written
---

## Symptom

In a knowledge base with more than 500 records, a rule started by hand or on a
schedule never reached the newer ones. The run reported success, and every
later run read the same oldest records again.

## Root cause

A run read its records with `ORDER BY created_at ASC LIMIT 500` and had no way
to go on after them. Nothing told the caller that records were left out.

## Fix

A run reads the ids of all records first and handles them in pages of 200. Each
page is one transaction that checks the caller's access again. The tags of a
page are read with one query instead of one per record.

A run that fails keeps the pages it finished. The next run starts from the
beginning, and records that already have the rule's result are not changed.

## How it was found

Code review of merged changes.

## Prevention

A Postgres test runs a rule over 601 records where only the last two match, and
runs it again to check that nothing changes the second time.

## Prior art

- `2026-12-27-pr289-read-long-agent-sessions-from-their-end.md`: the same
  ordered read with a limit hid the newer rows.
- `2026-12-25-pr284-keep-kb-search-and-rules-within-the-caller.md`: the
  caller's access belongs inside the query of every page.
