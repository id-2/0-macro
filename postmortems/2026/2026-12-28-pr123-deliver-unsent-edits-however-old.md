---
pr: 123
title: "fix(collaboration): send every unsent edit, only as its author"
date: 2026-12-28
area: "collaboration"
crates:
  - "collaboration"
  - "web"
paths:
  - "apps/web/src/features/block-ai/queries/ai-collab.ts"
  - "apps/web/src/features/block-canvas/queries/canvas-session.test.ts"
  - "apps/web/src/features/block-canvas/queries/canvas-session.ts"
  - "apps/web/src/features/block-fig/queries/fig-collab.ts"
  - "apps/web/src/features/block-form/queries/form-collaboration.test.ts"
  - "apps/web/src/features/block-form/queries/form-collaboration.ts"
  - "apps/web/src/features/block-md/comments/commentMarkCleanup.ts"
  - "apps/web/src/features/block-md/component/MarkdownDocument.tsx"
  - "apps/web/src/features/block-pptx/queries/presentation-collab.ts"
  - "apps/web/src/features/block-psd/queries/psd-collab.ts"
  - "apps/web/src/features/block-spreadsheet/queries/spreadsheet-session.ts"
  - "apps/web/src/features/block-write/queries/docx-session.ts"
  - "apps/web/src/features/projects/queries/production-project-description.ts"
  - "apps/web/src/features/projects/queries/project-description.test.ts"
  - "apps/web/src/features/projects/queries/project-description.ts"
  - "apps/web/src/lib/core/collab-surface/CollabMdSurface.tsx"
  - "apps/web/src/lib/core/collab-surface/account-copy.test.ts"
  - "apps/web/src/lib/core/collab-surface/account-copy.ts"
  - "apps/web/src/lib/core/collab-surface/createCollabSurface.ts"
  - "apps/web/src/lib/core/component/LexicalMarkdown/collaboration/CollabProvider.tsx"
  - "apps/web/src/lib/i18n/locales/en.ts"
  - "apps/web/src/lib/i18n/locales/en/unsent-edits.ts"
  - "apps/web/src/lib/i18n/locales/ru.ts"
  - "apps/web/src/lib/i18n/locales/ru/unsent-edits.ts"
  - "apps/web/src/lib/queries/storage/documentLoad/sync-document-context-loader.ts"
  - "apps/web/src/lib/queries/storage/documentLoad/sync-document-context.ts"
  - "apps/web/src/lib/service-clients/service-sync/source/helpers.test.ts"
  - "apps/web/src/lib/service-clients/service-sync/source/helpers.ts"
  - "apps/web/tests/functional/document-collaboration/fixture.tsx"
  - "packages/collaboration/src/collab/account-copy.test.ts"
  - "packages/collaboration/src/collab/account-copy.ts"
  - "packages/collaboration/src/collab/engine.ts"
  - "packages/collaboration/src/collab/late-delivery.test.ts"
  - "packages/collaboration/src/collab/testing.ts"
  - "packages/collaboration/src/collab/wal.test.ts"
  - "packages/collaboration/src/collab/wal.ts"
  - "apps/web/src/features/block-ai/ai-block.tsx"
  - "apps/web/src/features/block-ai/queries/ai-sync.ts"
  - "apps/web/src/features/block-fig/fig-block.tsx"
  - "apps/web/src/features/block-fig/queries/fig-sync.ts"
  - "apps/web/src/features/block-form/queries/form-layout-collaboration.ts"
  - "apps/web/src/features/block-psd/psd-block.tsx"
  - "apps/web/src/features/block-psd/queries/psd-sync.ts"
  - "apps/web/src/features/block-pptx/pptx-block.tsx"
  - "apps/web/src/features/block-pptx/queries/presentation-sync.ts"
  - "apps/web/src/features/block-write/DocxBlock.tsx"
  - "apps/web/src/features/block-write/queries/docx-document.ts"
  - "apps/web/src/features/block-md/component/Block.tsx"
  - "apps/web/src/features/block-md/component/MarkdownCollabProvider.tsx"
  - "apps/web/src/features/block-md/component/MarkdownDocument.guide.test.tsx"
  - "apps/web/src/features/block-md/component/TitleEditor.test.tsx"
  - "apps/web/src/features/block-md/definition.ts"
  - "apps/web/src/features/block-md/types.ts"
  - "apps/web/src/features/block-spreadsheet/SpreadsheetBlock.tsx"
  - "apps/web/src/features/block-spreadsheet/definition.ts"
  - "apps/web/src/features/block-write/queries/docx-session.test.ts"
  - "apps/web/src/features/drive-view/views/MarkdownDetail.tsx"
  - "apps/web/src/lib/core/block.ts"
  - "apps/web/src/lib/core/collab-surface/CollabMarkdownEditor.tsx"
  - "apps/web/src/lib/core/collab-surface/types.ts"
  - "apps/web/src/lib/core/component/LexicalMarkdown/component/decorator/SourceDocument.tsx"
  - "apps/web/src/lib/core/component/LexicalMarkdown/component/decorator/SyncedBlockPicker.tsx"
severity: user-facing
source: written
---

# fix(collaboration): send every unsent edit, only as its author

[#123](https://github.com/rox-one/rox/pull/123).

## Symptom

- A document edited offline and reopened more than 7 days later still showed the
  edits on that device, but nobody else ever got them. Edits made there afterwards
  did not reach the others either, with no error shown.
- On a shared browser, the next person to open the document saw the previous
  person's unsent edits and sent them under their own name.
- A canvas whose local snapshot was lost, but not its unsent edit, did not open in
  that browser once others had edited it.

## Root cause

On opening a document, `WALSyncer.setup` deleted undelivered entries older than
`WAL_TTL_MS` from the write-ahead log. The log was the only copy that could be
sent: the local snapshot kept the edits on screen, but it is shallow and never
sent. Later edits depend on the deleted ones, so the server held them as pending.

The log, the snapshot and the channel between tabs were keyed by document id only,
and the server credits an update to the account whose connection brings it. A tab
left open after someone else signed in also reconnected with a token of the new
account.

A canvas starts from the server's shallow snapshot. An edit older than that
snapshot's start cannot be replayed on it, and the load treated that as corrupt.

## Fix

The age limit is gone, with `pruneExpired`. Undelivered entries stay until the
server acknowledges them; delivered ones are still pruned after a snapshot.
Opening a document with unsent entries logs their number and the age of the oldest.

`openAccountCopy` keys the snapshot, the log and the tab channel by account and
document. The engine no longer opens a channel on its own. A connection takes only
tokens of the account whose edits it sends, an editor opens the copy of its
connection's account rather than of whoever is signed in by then, and each account
has its own gateway transport, whose routes callers of one document share. A tab
left open stays disconnected, with its edits stored, until its own account is
back. On a page still loading its user, Markdown and spreadsheets take the account
their token names. Other editors keep that session's unsent edits without an owner,
and the next page load asks about them.

Entries stored before have no owner. They are neither sent nor deleted. The
account that can edit the document is asked, once per page load, whether they are
its own; a yes moves them to that account. Snapshots stored before are ignored, so
a document opens from the server once after the update. On mobile it must be
opened online once before it opens offline.

A canvas that cannot replay an unsent edit sends it first and then starts from the
server's merged snapshot. If the server refuses, the canvas opens without the edit,
keeps it stored, and says so.

Edits deleted before this fix are not recovered. On a device that already lost
some, later edits to that document still wait on the server for the lost ones,
because the server acknowledges an update whose dependencies it lacks.

Still open:

- After edit access is lowered to comment, refused edits stay stored and hold back
  comments from that browser until access returns.
- When someone else signs in from another tab while a document stays open, what they
  type in that open document still counts as the first account's, except on a canvas.

## How it was found

Code reading while designing offline storage, then tests on the real classes. The
review of the age limit found the other two: removing the limit kept both cases
alive for longer than 7 days.

## Prevention

`late-delivery.test.ts` reopens a document 6, 8 and 400 days after an offline edit
and checks that this edit and the next one reach the server. `account-copy.test.ts`
opens one document under two accounts, and with edits that have no owner.
`helpers.test.ts` refuses another account's token and shared gateway routes.
`canvas-session.test.ts` opens a canvas with an unsent edit and no snapshot, with
the server accepting and refusing.
`createWALSyncSource` takes its store, so no caller gets one keyed by document alone.

## Prior art

- [#3807](https://github.com/macro-inc/macro/pull/3807) added the log and its age limit.
- [#9564](https://github.com/macro-inc/macro/pull/9564) sends unsent edits before a
  reset and keeps the unacknowledged ones: the same rule, that only an
  acknowledgement ends an entry's life.
- [#9257](https://github.com/macro-inc/macro/pull/9257) fixed reopened documents that
  dropped edits, on the connection side.
