---
pr: 0
title: "fix(markdown): move a block's discussions with it to another document"
date: 2026-12-27
area: "markdown"
crates:
  - "messages"
  - "document_storage_service"
  - "web"
  - "sdk"
paths:
  - "apps/web/src/features/block-md/component/block-move.ts"
  - "apps/web/src/features/block-md/comments/MessageCommentsProvider.tsx"
  - "apps/web/src/lib/queries/messages/marked-discussions.ts"
  - "apps/web/src/lib/queries/messages/sync.ts"
  - "crates/comms/messages/core/src/service.rs"
  - "crates/comms/messages/inbound/src/axum_router.rs"
  - "crates/comms/messages/outbound/src/pg_message_repo.rs"
severity: user-facing
source: written
---

# fix(markdown): move a block's discussions with it to another document

[#0](https://github.com/macro-inc/macro/pull/0).

## Symptom

After **Move to another document**, the block kept its highlight in the new
document, but the comments under it stayed in the old one as a conversation
about the whole document. When the move failed and the block came back, its
comments had lost their text too. A conversation on the whole block was
resolved, and an unsent one was lost, even when the block came back.

## Root cause

The block move carried the block, its ids and its permanent links. Discussions
belong to a document through `comms_messages.parent_entity_id` and
`comms_message_threads.parent_entity_id`, and nothing changed those. Taking the
marked text out of the old document looks like deleting it, so the editor
detached the discussion, and resolved one on the whole block.

## Fix

`POST /messages/document/{id}/threads/{root}/move` moves a discussion, its
replies and its old comment links to a document the caller can also edit, and
always sets the anchor, because the detach runs in no fixed order with it. The
editor reads the block's discussions before taking the block, moves them once
the other document has accepted it, and puts them back on their text when the
block comes back. While the move runs, `BLOCK_MOVE_COMMAND` tells the comments
to wait for the outcome before they act on the missing block. A discussion that also marks text outside the block stays.
So does another person's discussion when an editor moves the block to a
document of their own: its owner may delete any discussion, and a move must not
hand out that right.

Notifications sent earlier, and copied comment links that name the old
document, still open the old document.

## How it was found

Running the document acceptance scenarios in the app against a local stack.

## Prevention

`thread_moves` tests in the messages service and repository, and
`block-move-discussions.test.ts` over the whole move, including a failed one,
and `MessageCommentsProvider.test.tsx` for comments during a move.

## Prior art

- #12121: merging CRM records moves messages and threads in one statement; the
  same shape is used here.
- #12049: links and notifications keep the old parent id after a merge.
- #9479: write what depends on a mark only after sync has accepted the mark.
- #251: added the block move without its discussions.
