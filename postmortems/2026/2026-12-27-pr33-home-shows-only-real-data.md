---
pr: 33
title: "fix(home): show only real data on Home"
date: 2026-12-27
area: home
crates: []
paths:
  - "apps/web/src/features/home/bento/"
  - "apps/web/src/features/home/home-view.tsx"
  - "apps/web/src/features/video-tutorials/"
severity: user-facing
source: written
---

## Symptom

The new Home page showed every person invented figures and records as their
own: a 12 ms connection, 342k of 1M tokens used, 18.4 of 50 GB of storage, a
weekly activity line, and announcements of events that were never planned.
The news panel listed sample posts with invented votes. The
password and pull request widgets listed entries that belong to nobody. The
model and mode chosen in "Ask Rox" were ignored on submit, three differently
titled lessons all played the same video, and at least four of the eight listed
keyboard shortcuts do not exist.

## Root cause

Each widget fell back to a sample list when it got no `items`, so a widget
nobody had connected looked finished. The tests rendered the page without data
and asserted those samples. The page was switched on for everyone in the same
change that added it.

## Fix

- A widget's data is a required prop, and an empty list says it is empty. While
  the lists load, or when they fail to, the widgets say that instead.
- The status line shows the recent agents at work, once the list has loaded, and
  whether the lists are current.
- The news panel is gone from Home, because its posts are samples.
- Announcements, passwords and pull request reviews had no source, so those
  widgets are gone. A saved layout that names them still loads.
- "Ask Rox" no longer offers a model, a mode or mention chips, which had no
  effect on the message.
- Lessons come from the tutorial catalog, and shortcuts from the registered
  global commands, which also run on click. A command that can't run now is
  disabled, and touch screens show no shortcuts.
- Widgets titled "pinned", "today" or "my" list the most recently changed items
  and now say so.

## How it was found

Reading the merged change: the connected view never passed `passwordItems` or
`prReviewItems`, yet both widgets had rows.

## Prevention

The sample lists are deleted, so a widget without a source fails the type check.
A test renders Home for an empty workspace and expects empty widgets.

## Prior art

None found: searched the postmortems and the log for sample, placeholder and
fake data in the web app.
