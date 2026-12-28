---
pr: 131
title: "fix(activity): stop the page freezing on agent session rows"
date: 2026-12-28
area: "activity"
crates:
  - "web"
paths:
  - "apps/web/src/features/activity/context/activity-context.test.tsx"
  - "apps/web/src/features/activity/context/activity-context.tsx"
  - "postmortems/2026/2026-12-28-pr131-stop-the-page-freezing-on-agent-session-rows.md"
severity: user-facing
source: written
---

# fix(activity): stop the page freezing on agent session rows

[#131](https://github.com/rox-one/rox/pull/131).

## Symptom

The Activity page hung and never recovered when the feed held an agent session.

## Root cause

`createEntityOpener` builds a row's display inside a memo.
`agentSessionEntityDisplay` called `useAgentSessionMentionPreview` there, and its
`useQuery` reads its options while it is created. Those options read the live
batch's result, so the row's memo came to depend on it. Each result disposed the
preview and mounted it again; the new one joined the same batch, whose listener
loop in `live-batcher.ts` then had one more listener to call, without end.

## Fix

The preview is mounted in `untrack`. Its accessors still read the result, so the
title appears when it arrives.

## How it was found

Opening the page in a browser on a built app with agent sessions in the feed.
#95 had been checked with made-up rows only, which never mount the real preview.

## Prevention

A test mounts the display in a memo and delivers a result; it fails without the
fix. It mocks the preview, so it does not cover the batcher itself. A hook that
subscribes to data must not be mounted in a tracked scope; look at a page with real
queries before merging a change that adds one to a row.

## Prior art

- #95: added the session display.
- `usePropertyEntityDisplay` already mounts its previews in `untrack`, so that a
  live result does not dispose and reacquire the preview that produced it.
