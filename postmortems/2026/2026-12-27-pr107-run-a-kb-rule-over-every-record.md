---
pr: 107
title: "fix(kb): run a rule over every record"
date: 2026-12-27
area: "kb"
crates:
  - "kb_core"
  - "kb_outbound"
  - "web"
paths:
  - "crates/documents/kb/core/src/models.rs"
  - "crates/documents/kb/core/src/ports.rs"
  - "crates/documents/kb/core/src/service.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/smart_rules.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/tags.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/test.rs"
  - "apps/web/src/features/kb/queries/use-kb.ts"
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

A run reads the ids of all records first and filters them in pages of 200
without a lock. It changes the matching ones in transactions of 25, which check
the rule, the caller's access and the match again. The tags of a page are read
with one query instead of one per record.

A record that fails is tried alone and logged, and the run goes on; after 20 of
them it stops. Such a run keeps what it changed, starts the rule's routines for
it and then reports the error, so the web app now refreshes after a failed run
too. A rule that was edited or deleted during its run stops without routines.

A run still happens inside the request that started it. A closed connection can
end it early: records it changed stay changed, and the routines do not start.
Running the rule again handles the records that are left.

## How it was found

Code review of merged changes.

## Prevention

A Postgres test runs a rule over 601 records where only the last three match, and
runs it again to check that nothing changes the second time. More tests
cover a record that always fails, its effect on the rule's routines, and a rule
edited during its run.

## Prior art

- `2026-12-27-pr289-read-long-agent-sessions-from-their-end.md`: the same
  ordered read with a limit hid the newer rows.
- `2026-12-25-pr284-keep-kb-search-and-rules-within-the-caller.md`: the
  caller's access belongs inside the query of every page.
