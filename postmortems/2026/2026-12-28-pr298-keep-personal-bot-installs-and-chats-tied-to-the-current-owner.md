---
pr: 298
title: "fix(bots): keep personal bot installs and chats tied to the current owner"
date: 2026-12-28
area: bots
crates:
  - "web"
paths:
  - "apps/web/src/features/agent-dms/dm-opener.ts"
  - "apps/web/src/features/agent-dms/open-agent-dm.test.ts"
  - "apps/web/src/features/agent-dms/open-agent-dm.ts"
  - "apps/web/src/features/bot-profile/core/activity.test.ts"
  - "apps/web/src/features/bot-profile/core/activity.ts"
  - "apps/web/src/features/bot-profile/core/memory.ts"
  - "apps/web/src/features/bot-profile/queries/bot.ts"
  - "apps/web/src/features/bot-profile/queries/memory.test.ts"
  - "apps/web/src/features/bot-profile/scenarios/scenario-source.ts"
  - "apps/web/src/features/bot-profile/schedule/automations.test.ts"
  - "apps/web/src/features/bot-profile/schedule/cron.ts"
  - "apps/web/src/features/extensions/context/extensions-context.tsx"
  - "apps/web/src/features/extensions/extensions-settings-tab.tsx"
  - "apps/web/src/features/extensions/primitives/bots.test.ts"
  - "apps/web/src/features/extensions/primitives/bots.ts"
  - "apps/web/src/features/extensions/queries/bots.ts"
  - "apps/web/src/features/extensions/route-views.tsx"
  - "apps/web/src/features/extensions/tests/fake-bots.ts"
  - "apps/web/src/features/settings/computers/views/computer-setup-dialog.tsx"
  - "docs/agent-guide/ai-chat.md"
  - "postmortems/2026/2026-12-28-pr298-keep-personal-bot-installs-and-chats-tied-to-the-current-owner.md"
severity: user-facing
source: written
---

# fix(bots): keep personal bot installs and chats tied to the current owner

[#298](https://github.com/id-2/rox/pull/298).

## Symptom

The gallery could open a deleted bot or keep showing the opening screen after a failed chat request.
A late response could take a later sign-in to the previous chat. Pasted notes could also span several
entries, the calendar accepted broken ranges and the activity list could repeat a pending decision.

## Root cause

The gallery trusted cached template origins without a current ownership check. A pending navigation
outlived its view and sign-in. Note and calendar parsing lost input boundaries. Activity joined
decisions and sessions before both sources had caught up.

## Fix

Scope template reads and chat navigation to the current sign-in. Match live personal bots, refresh on
deletion and fall back to the profile on failure. Keep one pasted entry, validate whole time fields
and match outstanding decisions once.

Keep owner-scoped installs visible during a directory failure and retry failed reads. Bind each
completion to the sign-in and attempt that started it. Leaving a card cancels both success and
failure navigation. Computer setup closes only when the conversation is ready.

## How it was found

The install and return paths were traced across a deletion, a delayed read and a failed chat open.
Calendar, memory and activity fixtures reproduced the input and ordering cases.

## Prevention

Exercise fresh installation after deletion, delayed success and failure after sign-in, motion between
two bot chats and recovery from a failed open. Cover pasted lines, invalid schedule fields and
overlapping activity updates. Replay an older apply and two overlapping status checks. Each
successful installation may announce and open only once.

## Prior art

#269 (95c28f45f5, 04cd15d68f) already reuses a personal bot per owner and template.
#11297 (9cfa25ce6b) established direct conversations for personas.
#12357 (c192a444d2) addressed stale directory removals.
