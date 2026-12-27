---
pr: 0
title: "fix(ai-editing): keep agents from garbling each other's edits"
date: 2026-12-27
area: "ai-editing"
crates:
  - "ai_editing_service"
  - "collaboration"
paths:
  - "services/ai_editing_service/src/run-edit.ts"
  - "services/ai_editing_service/src/session-turn.ts"
  - "services/ai_editing_service/src/turn-queue.ts"
  - "services/ai_editing_service/src/ai-editing/seen-document.ts"
  - "services/ai_editing_service/src/ai-editing/runtime.ts"
  - "packages/collaboration/src/collab/engine.ts"
severity: user-facing
source: written
---

# fix(ai-editing): keep agents from garbling each other's edits

[#0](https://github.com/macro-inc/macro/pull/0).

## Symptom

Two agents that edited one paragraph at the same time both reported success and
left broken text. Replacing "Q3" with "Q4" and with "Q1" gave "Q14". Two
rewrites of the paragraph were mixed letter by letter. An agent that had read
the paragraph earlier replaced it and silently dropped the other agent's change.

## Root cause

Each edit session is an ordinary collaborator with its own copy of the
document. Loro merges concurrent text changes by character, which suits people
who see each other type, not two whole-text replacements. Nothing ordered the
sessions: `dispatch.ts` makes overlapping coders wait for each other, but only
inside one session. Nothing compared a block with the version the model had
read, so `setText` and removals overwrote whatever was there.

## Fix

Sessions write in turns. A `DocumentTurn` Durable Object per document passes one
turn around; a session holds it for one `runCode` call, reads what the server
holds before it writes, and passes the turn on once the server has confirmed the
result, sending it again if needed. Models still think in parallel. `SeenDocument` refuses an op that would
discard a change the model has not read, and shows the model the current text.

The new Durable Object class needs the `v1` migration in `wrangler.toml`, which
the normal deploy applies. The worker does not need any other service released
first.

## How it was found

Running the document acceptance scenarios: several agents edit one fragment.
Reproduced with two real edit sessions, an in-memory sync service and scripted
models.

## Prevention

`concurrent-edits.test.ts` runs two sessions on one paragraph, with and without
typing, with slow delivery and with lost writes. `turn-queue.test.ts` covers waiting, giving up
and a lost holder; `seen-document.test.ts` covers unread changes in text and
tables.

## Prior art

- #13970: writes the document body against a base version and retries. A strict
  document version does not fit here, because any keystroke anywhere would fail
  the edit, so the check is per block.
- #281: a concurrent edit was dropped because the merge base was missing.
