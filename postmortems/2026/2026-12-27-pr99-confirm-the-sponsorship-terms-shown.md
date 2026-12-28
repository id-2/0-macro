---
pr: 99
title: "fix(routines): confirm the sponsorship terms the person was shown"
date: 2026-12-27
area: "scheduled_action"
crates:
  - "scheduled_action_core"
  - "web"
paths:
  - "crates/ai/routines/scheduled_action/core/src/sponsorship.rs"
  - "apps/web/src/features/routines/components/routine-schedule-settings.tsx"
severity: user-facing
source: written
---

# fix(routines): confirm the sponsorship terms the person was shown

## Symptom

A person agreeing to pay for a routine agreed to whatever the routine did at
that moment. If someone else had changed its actions after the page opened, the
payer consented to actions they had not seen.

## Root cause

The request to confirm carried only the spending ceiling and the end date. The
server read the current routine and signed that.

## Fix

The page sends the digest of the terms it shows. The server refuses the
confirmation with a conflict when the routine's current digest differs, and the
page then says that the routine changed, loads the current terms and keeps the
ceiling the person typed. The field is optional, so a tab opened
before the release can still confirm; such a tab is not protected.

## How it was found

Code review of the merged sponsorship pull requests.

## Prevention

A test changes a routine and confirms with the digest from before the change.

## Prior art

- A confirmed plan runs only the code the person confirmed:
  `postmortems/2026/2026-12-27-pr0-run-only-the-confirmed-code.md`.
