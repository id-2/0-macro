---
pr: 58
title: "fix(web): give the agents quick actions a destination"
date: 2026-12-27
area: "web"
crates: []
paths:
  - "apps/web/src/components/app/section-quick-bar/section-quick-registry.ts"
  - "apps/web/src/features/agents-view/AgentsView.tsx"
severity: user-facing
source: written
---

# fix(web): give the agents quick actions a destination

[#58](https://github.com/rox-one/rox/pull/58).

## Symptom

On the Agents page, pressing "New agent", "Prompt library" or "Run log" in
the quick actions bar opened nothing and gave no reason.

## Root cause

The tiles were declared before their pages were connected. The dispatcher
dropped an action key it didn't know, so the press ended without an error.
Permissions, focus and start-up order play no part: the tiles are plain
buttons that receive the press. The earlier fix removed two of these tiles
instead of connecting them, which stopped the dead press but also took the
actions away.

## Fix

The Agents page passes a handler for each of the three: agents, skills and
routines. Their descriptions wrap instead of being cut. When the plan allows
no more agents, the agents page says so.

## How it was found

A user pressed the tiles in a build made before the earlier fix. That the
build was older is an assumption; the behaviour matches the code before it.

## Prevention

A test presses each tile and checks the page it opens. The bar still shows
only tiles that have a handler.

## Prior art

[#277](2026-12-25-pr277-remove-quick-actions-that-do-nothing.md) made action
keys a closed type and hid tiles without a handler. Lesson: hiding a dead
control fixes the press, and the action still has to be offered somewhere.
