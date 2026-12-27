---
pr: 0
title: "fix(markdown): put the cursor in the document search when moving a block"
date: 2026-12-27
area: "markdown"
crates:
  - "web"
paths:
  - "apps/web/src/features/block-md/component/OutlineActions.tsx"
  - "apps/web/src/lib/core/component/LexicalMarkdown/component/decorator/SyncedBlockPicker.tsx"
severity: user-facing
source: written
---

# fix(markdown): put the cursor in the document search when moving a block

[#0](https://github.com/macro-inc/macro/pull/0).

## Symptom

**Move to another document** opened a search field without the cursor in it.
Typing a document's name ran keyboard shortcuts instead: "m" opened the dialog
that moves the whole document to a folder, and "t" opened the tag picker.

## Root cause

The field relied on the `autofocus` attribute. Browsers ignore it for an
element added after something on the page already had the focus, which is always
so here.

## Fix

The move picker focuses its search field when it opens. The synced block picker,
which uses the same search, is unchanged: a draft can appear in a document that
is only being opened, and must not take the cursor there.

## How it was found

Running the document acceptance scenarios in the app with a keyboard.

## Prevention

`SyncedBlockPicker.test.tsx` checks who gets the focus.

## Prior art

- #14256: keys typed into the chart data grid before its editor had the focus
  went elsewhere. The same class of defect in another surface.
