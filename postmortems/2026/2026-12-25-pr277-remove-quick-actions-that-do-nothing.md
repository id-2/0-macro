---
pr: 277
title: "fix(web): show only quick actions that do something"
date: 2026-12-25
area: "web"
crates: []
paths:
  - "apps/web/src/components/app/section-quick-bar/section-quick-registry.ts"
  - "apps/web/src/components/app/section-quick-bar/SectionQuickBar.tsx"
  - "apps/web/src/components/app/section-quick-bar/use-section-quick-prefs.ts"
severity: user-facing
source: written
---

# fix(web): show only quick actions that do something

[#277](https://github.com/id-2/0-macro/pull/277).

## Symptom

Most buttons in the quick actions bar did nothing when clicked, among them
"write an email" in Mail and "new agent" in Agents. Appearance settings
offered the bar for 16 sections, while only seven showed it.

## Root cause

The registry declared tiles for every planned section before their actions
existed. An action key was an optional free-form string, and the dispatcher
ended in `default: return` inside a `try/catch` that dropped errors. No
section passed its own handler, so an unknown key failed silently.

## Fix

An action key is now a closed type, and the bar shows a tile only when its
section or the shared list has a handler for it. Tiles and sections without
an implementation are gone from the registry, so settings no longer list
them. The remaining tiles call the actions their sections already had. Saved
choices drop tiles that no longer exist.

## How it was found

Code review of the merged interface overhaul.

## Prevention

Tests check that a tile without a handler is not shown, that a click runs
only its own action, and that old saved choices still reorder in one step.

## Prior art

No earlier postmortem covers this class. The bar came with
[#204](https://github.com/id-2/0-macro/pull/204), and commit 1d220752a1
restored some of its mounts without passing any actions.
