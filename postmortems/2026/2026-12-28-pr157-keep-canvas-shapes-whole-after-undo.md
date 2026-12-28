---
pr: 157
title: "fix(canvas): keep shapes whole when undo returns them from a deleted group"
date: 2026-12-28
area: "canvas"
crates:
  - "graphics"
  - "loro-mirror"
paths:
  - "packages/graphics/src/loro/history-registers.ts"
  - "packages/graphics/src/loro/backend.ts"
  - "packages/loro-mirror/src/core/tree.ts"
severity: user-facing
source: written
---

# fix(canvas): keep shapes whole when undo returns them from a deleted group

[#157](https://github.com/rox-one/rox/pull/157)

## Symptom

A shared canvas stopped opening for everyone with "Invalid tree: id: Value is
required". Four actions are enough: one person groups two shapes inside a group,
another ungroups the outer group at the same time, their edits meet, and the
first person undoes.

## Root cause

Ungrouping deletes the outer group, and the shapes the first person had just
moved under it went with it. Undo moves them back into the scene, but Loro's
`UndoManager` (1.19.1) also writes a deletion for every register the undone step
had not written: id, kind, fill and the rest. The deletions are ordinary
operations, so every replica got shapes without an id. The scene reader requires
an id on each node and threw for the whole board.

## Fix

- Undo and redo remember what the deleted nodes hold and write back the
  registers a returned node lost. Nothing is remembered until another person has
  edited the board in this session.
- The reader leaves out a node without an id, with its subtree, and writes keep
  it. The write back is a second commit, and the app sends each commit by itself,
  so others read the board between the two. Boards damaged earlier open again
  without the damaged shapes.

## How it was found

Comparing random edits, undo and redo of two peers with a scene read from
scratch, while speeding up large boards.

## Prevention

Tests cover the four actions, every single update of such an undo, and a board
that holds a damaged node. The random comparison also runs the seed that found
this. What a shape damaged earlier held is not recovered.

## Prior art

No earlier fix of this error was found.

- [#9593](https://github.com/macro-inc/macro/pull/9593): the reader skips and
  keeps nodes of kinds it does not know; a node without an id now follows the
  same rule.
