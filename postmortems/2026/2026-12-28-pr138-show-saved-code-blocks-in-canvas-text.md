---
pr: 138
title: "perf(canvas): keep boards with thousands of nodes responsive"
date: 2026-12-28
area: "canvas"
crates:
  - "web"
paths:
  - "apps/web/src/lib/core/component/LexicalMarkdown/component/core/StaticMarkdown.tsx"
  - "apps/web/src/lib/core/component/LexicalMarkdown/component/core/StaticMarkdown.test.tsx"
severity: user-facing
source: written
---

# perf(canvas): keep boards with thousands of nodes responsive

[#138](https://github.com/rox-one/rox/pull/138). The commit
`fix(canvas): show saved code blocks in text that is not being edited`.

## Symptom

A code block in a canvas text box, Mermaid source included, was visible only
while the box was being edited. Once editing ended the block was gone from the
canvas and from its exports; the saved text still held it.

## Root cause

Editors replace `CodeNode` with `CustomCodeNode`, which serializes as
`custom-code`. The read-only renderer (`StaticMarkdown`) only rendered nodes
whose type was `code`, so a saved block matched no renderer and rendered as
nothing.

## Fix

The code renderer accepts `custom-code` beside `code`.

## How it was found

Building a board with code blocks to measure the canvas on a large scene.

## Prevention

A unit test renders a saved `custom-code` block statically. Nodes the renderer
does not know still render as nothing without a warning.

## Prior art

- [#1194](https://github.com/macro-inc/macro-internal/pull/1194): lists saved as
  `task-list` vanished from the same renderer for the same reason.
