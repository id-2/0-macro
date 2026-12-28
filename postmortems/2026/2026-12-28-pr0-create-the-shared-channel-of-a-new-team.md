---
pr: 0
title: "fix(auth): create the shared channel of a new team"
date: 2026-12-28
area: auth
crates:
  - authentication_service
paths:
  - services/authentication_service/src/service/provisioning.rs
severity: user-facing
source: written
---

# Teams made from the account page never got their shared channel

## What broke

A team made from the account page or the owner panel gets its "general" channel
from a background step. The step always ended in `lookup_team_owner_failed` and
was tried again for as long as the team existed, up to every 30 minutes. The
team had no shared channel, so people who joined it were added to none.

Teams made through the older team service were not affected: that path makes the
channel itself and never queues this step.

## Root cause

The query for the channel's owner read `role` and `created_at` from `team_user`.
The table has `team_role` and no creation time. The query was built at run time,
so nothing compared it with the schema. The error was replaced with a code
before anyone could log it, and the tests used a fake in place of the query.

## Fix

The query is a compile-time checked one in its own function: the team's owner,
else an admin, else any member. Both failures of the step are logged. Steps
already queued succeed on their next try. A team that already has a "general"
channel keeps it.

## Prior art

No earlier fix of a query that names a missing column was found.

## Lessons

- A runtime query has no check until it runs. Use the checked macros, and give a
  query a test against a real database, not only a fake of the trait around it.
- Log the cause where an error is turned into a code. A step that fails the same
  way forever should not need a code review to be found.
