---
pr: 33
title: "fix(web): hold back document blocks that older tabs delete"
date: 2026-12-27
area: "web"
crates:
  - "web"
paths:
  - "apps/web/src/lib/core/constant/featureFlags.ts"
  - "apps/web/src/lib/core/component/LexicalMarkdown/plugins/text-paste/textPastePlugin.ts"
  - "apps/web/src/lib/core/component/LexicalMarkdown/plugins/actions/available-actions.ts"
  - "apps/web/src/features/block-md/component/BlockWhiteboard.tsx"
severity: user-facing
source: written
---

# fix(web): hold back document blocks that older tabs delete

[#33](https://github.com/rox-one/rox/pull/33).

## Symptom

Not seen by a user: found before release. During a release two people can edit one document from an old and a new build. When the new one adds a synced block, the old tab's next edit removes the block and the text typed with it, for everyone. A whiteboard section, arrow, image or nested board disappears the same way.

## Root cause

The old editor has no `synced-block` node. Parsing the merged state throws `type "synced-block" not found`, so the tab keeps its previous content and drops the whole update. Its next save writes that content over the shared document. For whiteboard elements the old build ignores the unknown state group, and its next save removes it. The readers and the writers of both formats were to ship in one release.

## Fix

The readers ship on. The writers are behind `ENABLE_NEW_DOCUMENT_BLOCKS`, off by default: the slash menu entry, the block link paste and the whiteboard's add buttons. The runbook says when to turn it on. The editor version was not raised: every edit stamps it, so a rolled back build would refuse all documents edited in the new one.

## How it was found

A release rehearsal ran the old build's own sync code against documents written by the new one.

## Prevention

Tests cover the menu and the paste with the switch off and on, and the flag ledger lists the switch. No check stops a later format from shipping with its writers on; [the runbook](../../docs/runbooks/release-compatibility.md) describes the order.

## Prior art

- The editor version gate in `LexicalMarkdown/version.ts` came from the same loss on unknown nodes. It protects a tab only when the version is raised.
- `ENABLE_MARKDOWN_SEARCH_TEXT` is off for the same reason: it changes the live sync format.
- 481f8f511 keeps saved views of a newer build exactly as stored.
