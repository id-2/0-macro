---
pr: 123
title: "fix(collaboration): deliver unsent edits however old they are"
date: 2026-12-28
area: "collaboration"
crates:
  - "collaboration"
  - "web"
paths:
  - "apps/web/src/features/block-md/comments/commentMarkCleanup.ts"
  - "apps/web/src/features/block-form/queries/form-collaboration.test.ts"
  - "packages/collaboration/src/collab/late-delivery.test.ts"
  - "packages/collaboration/src/collab/testing.ts"
  - "packages/collaboration/src/collab/wal.test.ts"
  - "packages/collaboration/src/collab/wal.ts"
severity: user-facing
source: written
---

# fix(collaboration): deliver unsent edits however old they are

[#123](https://github.com/rox-one/rox/pull/123).

## Symptom

A document edited offline and reopened more than 7 days later still showed the
edits on that device, but nobody else ever got them. Edits made there afterwards
did not reach the others either, with no error shown.

## Root cause

On opening a document, `WALSyncer.setup` deleted undelivered entries older than
`WAL_TTL_MS` from the write-ahead log. The log was the only copy that could be
sent: the local snapshot kept the edits on screen, but it is shallow and never
sent. Later edits depend on the deleted ones, so the server held them as pending.

## Fix

The age limit is gone, with `pruneExpired`. Undelivered entries stay until the
server acknowledges them; delivered ones are still pruned after a snapshot. The
stored format is unchanged. Opening a document with unsent entries logs their
number and the age of the oldest.

Edits deleted before this fix are not recovered. On a device that already lost
some, later edits to that document still wait on the server for the lost ones,
because the server acknowledges an update whose dependencies it lacks.

## How it was found

Code reading while designing offline storage, then a test on the real classes.

## Prevention

`late-delivery.test.ts` reopens a document 6, 8 and 400 days after an offline edit
and checks that this edit and the next one reach the server. `wal.test.ts` checks
that old undelivered entries are sent in order, and kept while they cannot be sent.

## Prior art

- [#3807](https://github.com/macro-inc/macro/pull/3807) added the log and its age limit.
- [#9564](https://github.com/macro-inc/macro/pull/9564) sends unsent edits before a
  reset and keeps the unacknowledged ones: the same rule, that only an
  acknowledgement ends an entry's life.
- [#9257](https://github.com/macro-inc/macro/pull/9257) fixed reopened documents that
  dropped edits, on the connection side.
