---
pr: 284
title: "fix(kb): keep semantic search and rule routines within the caller"
date: 2026-12-25
area: "kb"
crates:
  - "kb_core"
  - "kb_outbound"
paths:
  - "crates/documents/kb/core/src/service.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/search.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/smart_rules.rs"
severity: user-facing
source: written
---

# fix(kb): keep semantic search and rule routines within the caller

[#284](https://github.com/id-2/0-macro/pull/284).

## Symptom

Three faults in the knowledge base:

- A search by meaning lost a person's own records once other people had enough
  nearer ones. Matches by word still showed.
- Renaming a record made it findable by meaning only through its new name.
- Anyone who could edit a shared database could make its Smart Rules start
  another person's routine, or choose what it ran on. A person who lost access
  to a database kept having their routines started by it.

## Root cause

The semantic half of the search took the 200 nearest records of all accounts
and checked access afterwards. A record's embedding was computed from only the
fields an edit carried. Smart Rules start routines as the rule's creator, but
updating a rule asked only for edit access to the database, and starting one
asked for nothing.

## Fix

The search takes the nearest of the records the caller can read and asked for,
measured exactly instead of through the approximate index, which knows nothing
of access. An edit of the name or the text reads the other before embedding.
Only a rule's creator may
switch on a rule that starts routines, or change its trigger, schedule, filter
or actions, or start its routines by running it by hand. A rule starts routines
only while its creator can edit the database.

## How it was found

Code review of the merged knowledge base pull requests.

## Prevention

Tests cover 300 nearer records of another account, edits of one field, and what
an editor other than the creator may change or start.

## Prior art

- Another query applies its filters before the page limit:
  [#11050](https://github.com/macro-inc/macro/pull/11050).
- Only a person may change what a routine with the owner's identity does:
  [#11063](https://github.com/macro-inc/macro/pull/11063).
