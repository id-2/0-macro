---
pr: 33
title: "fix(workspace-layouts): ask background tabs before opening a saved layout"
date: 2026-12-27
area: "workspace-layouts"
crates:
  - "@coparse/web"
paths:
  - "apps/web/src/components/app/tab-layout/tab-manager.ts"
  - "apps/web/src/components/app/tab-layout/tests/tab-manager.test.ts"
  - "apps/web/src/lib/split-router/router/layout.ts"
  - "apps/web/src/features/workspace-layouts/AGENTS.md"
severity: user-facing
source: written
---

# fix(workspace-layouts): ask background tabs before opening a saved layout

## Symptom

In the desktop app, opening a saved layout closed background tabs without a
question. An unsaved calendar event, saved view or password entry in one of
them was lost, while the same draft in the active tab asked first.

## Root cause

Opening a layout closes every tab. `replaceTabs` ran leave guards for the active
tab's panes only and dropped the parked panes of the other tabs with
`discardPanes`, which asks nobody. The parked panes are still mounted and keep
their drafts.

## Fix

`showLayout` and `openLayout` take `closeParked`: parked panes that leave with
the open ones, through their guards. `replaceTabs` passes every parked pane, so
one refusal keeps the whole window as it was.

Not covered: closing a single background tab, and unmounting the oldest one when
more than five are parked, still ask nobody. Both behaved so before saved
layouts.

## How it was found

Code review of the saved layouts change, then a failing test.

## Prevention

A tab manager test has a background pane refuse, checks that no tab closes, then
lets it agree and checks that nothing of the old tabs stays mounted.

## Prior art

None found in `postmortems/` for parked tabs or leave guards.
