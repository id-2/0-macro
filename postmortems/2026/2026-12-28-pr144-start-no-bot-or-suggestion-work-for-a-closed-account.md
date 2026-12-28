---
pr: 144
title: "fix(routines): start no bot or suggestion work for a closed account"
date: 2026-12-28
area: "routines"
crates:
  - "scheduled_action_outbound"
  - "suggestion_generation_outbound"
paths:
  - "crates/ai/routines/scheduled_action/outbound/src/pg_initiatives.rs"
  - "crates/ai/suggestions/suggestion_generation/outbound/src/pg_generation_repo.rs"
  - "docs/runbooks/rox-owner-admin.md"
severity: user-facing
source: written
---

# fix(routines): start no bot or suggestion work for a closed account

## Symptom

After an account closed, its personal bot could still look through the owner's
mail and messages each working morning and post proposals. The nightly
suggestions could still start agent sessions for up to a week.

## Root cause

The earlier fix put the closed-account check in every claim of
`scheduled_action`. These two kinds of background work have queues of their own,
`bot_background_initiative` and `suggestion_audience`, which nobody listed then.
Closing an account leaves both rows, and the bot, in place.

## Fix

The bot store skips closed owners when it lists bots, takes a day and asks
whether to go on, so a look in progress stops at its next step. Every suggestion
generation starts with one insert, which now refuses a closed account.

Not covered: a generation or routine run already started may finish.

## How it was found

Repeating the release check on the commit that added routine trials, by reading
every periodic job of the agent service, then failing tests.

## Prevention

A test per store closes one account, checks that nothing starts for it while
another account's work does, and that restoring it lifts the refusal. Another
covers a routine's trial. The runbook's release criteria name both crates.

## Prior art

- 2026-12-27-pr33-end-a-closed-accounts-work: the same check for scheduled,
  event and waiting runs.
