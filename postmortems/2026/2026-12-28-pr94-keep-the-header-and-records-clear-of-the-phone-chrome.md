---
pr: 94
title: "fix(kb): keep the header and records clear of the phone chrome"
date: 2026-12-28
area: "kb"
crates:
  - "web"
paths:
  - "apps/web/src/components/app/section-quick-bar/SectionQuickBar.tsx"
  - "apps/web/src/features/drive-view/drive-redesign-entry.tsx"
  - "apps/web/src/features/kb/components/KbInspectorPane.tsx"
  - "apps/web/src/features/kb/components/KbRecordList.tsx"
  - "apps/web/src/features/kb/views/KbView.tsx"
severity: user-facing
source: written
---

# fix(kb): keep the header and records clear of the phone chrome

[#94](https://github.com/rox-one/rox/pull/94).

## Symptom

On a phone the shell's Back button covered the Knowledge Base navigation button
and touched the title, and the header buttons were faded. With a mouse, the last
quick action tile was cut off when the list pane was narrow.

On a touch screen a Drive link to a document or a task showed an error panel
instead of the document.

## Root cause

On touch the split header floats over the view, and each view has to reserve
`--mobile-content-inset-top` and `--mobile-content-inset-bottom` itself. The
Knowledge Base reserved neither. The quick action bar used a swipe row for every
pane under 28rem, including panes on a computer, where nothing suggests a swipe.

Document and task details publish their name to the breadcrumbs around them. The
desktop Drive workspace provides them; the touch one rendered the same routes
without them, so every such detail threw while it rendered.

## Fix

The Knowledge Base root reserves the top inset, and its two scrollers reserve
the bottom one. Quick action tiles wrap in narrow panes without a touch screen.

The touch Drive workspace is wrapped in the same breadcrumbs as the desktop one.

## How it was found

A browser pass over the built app at 390 px and 1440 px, and a Drive link
opened on a phone-sized touch screen.

## Prevention

No automated check: jsdom has no layout. Checked in a browser with test data at
390 px, and the tile bar at pane widths from 280 to 920 px. A document link was opened on touch at 390 px
with a mocked server: it failed before the fix and opens after it. It also opens
at 1024 px.

## Prior art

- #58 and #277 changed which quick actions are shown, not their layout.
- No earlier postmortem covers a view that misses the touch insets.
