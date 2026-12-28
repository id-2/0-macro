---
pr: 99
title: "fix(markdown): keep the page while a block moves"
date: 2026-12-27
area: documents
paths:
  - "apps/web/src/features/block-md/component/block-move.ts"
  - "apps/web/src/features/block-md/component/block-move-discussions.test.ts"
  - "apps/web/src/lib/core/util/reloadForNewerBuild.ts"
  - "apps/web/src/features/database/primitives/table-controller.ts"
  - "apps/web/src/features/database/primitives/draft-rows.ts"
crates:
  - "web"
severity: user-facing
source: written
---

## Symptom

A block that was being moved to another document could disappear when the page
was reloaded before the move finished. The app can also do this reload itself,
to start a newer build.

After a move, one failed request left a permanent link pointing at the old
document. It was not tried again.

## Root cause

A move takes the block out of its document before the other document accepts
it, so nothing typed meanwhile is lost. Until then only the page holds the
block. Nothing kept the page open.

The server answers a conflict with the note that the caller retries, and
repeating a finished move changes nothing. The caller did not retry.

## Fix

From the moment the block is taken until the move settles, the app does not
reload by itself, and closing or reloading the page asks first. The guard is
the one database edits use, moved to the shared reload module.

A failed permanent link update is repeated once, as discussions already are.

A crash or a closed app still loses a block in that short time.

## How it was found

Code review of merged changes.

## Prevention

Tests check that leaving asks first and that automatic reloads are held while
the other document has not answered, for an accepted and a refused block, and
that both end afterwards. Two more tests cover the repeated link update.

## Prior art

- `2026-12-10-pr628-keep-a-pipeline-edit-until-it-is-saved-or-shown-as-failed.md`:
  hold the page from the write until its answer.
- `2026-12-27-pr34-move-discussions-with-a-block.md`: the same move has later
  steps, and repeating them must be safe.
- `7c2e044af4`: added the move.
