---
pr: 281
title: "fix(markdown): keep typing when a list item moves in a synced document"
date: 2026-12-25
area: "markdown"
crates:
  - "web"
  - "sync_service"
paths:
  - "apps/web/src/lib/core/component/LexicalMarkdown/collaboration/list-insertion.ts"
  - "apps/web/src/lib/core/component/LexicalMarkdown/loroSyncState.test.ts"
  - "apps/web/tests/functional/document-collaboration.spec.ts"
  - "apps/web/tests/functional/document-collaboration/fixture.tsx"
  - "apps/web/tests/functional/document-collaboration/index.html"
  - "apps/web/tests/functional/vite.config.ts"
  - "postmortems/2026/2026-12-25-pr281-keep-typing-when-a-list-item-moves-in-a-synced-document.md"
  - "services/sync_service/README.md"
  - "services/sync_service/tests/utils.ts"
  - "services/sync_service/tests/worker.mts"
severity: user-facing
source: written
---

# fix(markdown): keep typing when a list item moves in a synced document

[#281](https://github.com/id-2/0-macro/pull/281).

## Symptom

No user report. When one person moved a list item while another typed in it,
the typing stayed out of the document. Its author got a notice with a copy.

## Root cause

`replayWindow` built the state before the move with Loro's `forkAt()`, which
throws "Not implemented: fork_at on shallow docs". The sync service sends a
shallow snapshot when a document opens, so the merge failed for every such
document. `list-edit-recovery.ts` treats any failure as "cannot merge" and
shows the notice, which hid the error.

## Fix

`replayWindow` uses `fork()` and then `checkout()`, which work on shallow
documents and leave the open document untouched.

## How it was found

A two-browser test against the built sync worker. The unit tests all started
from full documents.

## Prevention

A unit case for a document opened from a shallow snapshot, and
`document-collaboration.spec.ts`, which runs on request and not in CI. Tests of
code that reads Loro history should start from a shallow snapshot.

## Prior art

None found.
