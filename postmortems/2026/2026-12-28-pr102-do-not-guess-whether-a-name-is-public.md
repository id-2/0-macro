---
pr: 102
title: "fix(usage): say nothing about the public name until it is known"
date: 2026-12-28
area: usage
crates:
  - "web"
paths:
  - "apps/web/src/features/usage/usage.tsx"
  - "apps/web/src/features/usage/core/public-stats.ts"
  - "apps/web/src/features/usage/views/usage-settings.tsx"
  - "apps/web/src/features/usage/context/usage-context.ts"
severity: user-facing
source: written
---

## Symptom

Usage settings said that the person's username is shown on the public stats
site before the site had answered, and kept saying so when the person was
signed out there or the site answered with an error status. A person who had
hidden the name was told that it is public, with no error next to it.

## Root cause

The visibility signal started as `public`. A failed response returned early and
one without a user left the start value, so an unread choice looked like a saved
one.

## Fix

The visibility starts unknown. While it is, the row describes no state and has
no button. A signed-out person is asked to sign in on the stats site, and any
other failed response shows that the site can't be reached.

## How it was found

Code review of merged pull requests.

## Prevention

`claims nothing about the public name while it is unknown` for the row, and
`claims no choice when the site names none` and `tells a signed-out person from
a failing site` for reading the answer.

## Prior art

- `0bab96007f`: stopped the toggle during the read, but kept the start value.
- `2026-12-10-pr561-ask-for-a-retry-when-the-phone-rollout-flag-can-t-be-read.md`:
  a failed read taken for "off".
- `2026-12-12-pr1195-show-only-a-fresh-who-can-see-this-answer-and-close-new-records-with-one-escape.md`:
  a privacy menu that showed an answer it had not read afresh.
