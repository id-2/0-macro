---
pr: 132
title: "fix(desktop): release the menu bar icon on the main thread at quit"
date: 2026-12-28
area: "desktop"
crates:
  - "src-tauri"
paths:
  - "apps/web/tauri/src-tauri/src/desktop/activity.rs"
severity: user-facing
source: written
---

# fix(desktop): release the menu bar icon on the main thread at quit

[#132](https://github.com/rox-one/rox/pull/132).

## Symptom

Quitting the macOS app sometimes ended in a crash (`SIGTRAP`) instead of a
clean exit.

## Root cause

The task that draws the menu bar icon runs on a worker thread and shared
ownership of the icon. At quit it left its loop and dropped its reference
there. When Tauri had already released its own copy, that drop was the last
one, so AppKit tore the status item down off the main thread and aborted the
process.

## Fix

The app state now owns the icon and releases it in `RunEvent::Exit`, on the
main thread. The drawing task holds a weak reference and upgrades it only
inside closures that run on the main thread.

## How it was found

A test build crashed on `Cmd+Q`. The system log showed AppKit's "threading
violation: expected the main thread" on a worker thread, right after the
status bar teardown.

## Prevention

No automated test: the crash needs AppKit and a running app. Six quits in a
row of a build with the fix exited cleanly.

## Prior art

None found.
