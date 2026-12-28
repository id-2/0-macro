---
pr: 119
title: "fix(auth): create the shared channel of a new team"
date: 2026-12-28
area: auth
crates:
  - authentication_service
paths:
  - "services/authentication_service/src/service/provisioning.rs"
severity: user-facing
source: written
---

# Teams made from the account page never got their shared channel

## What broke

A team made from the account page or the owner panel gets its "general" channel
from a background step. The step always ended in `lookup_team_owner_failed` and
was tried again for as long as the team existed, up to every 30 minutes. The
team had no shared channel, so people who joined it were added to none.

Teams made through the older team service had the same failing step, but no
visible harm: that path makes a channel named after the team by itself.

## Root cause

The query for the channel's owner read `role` and `created_at` from `team_user`.
The table has `team_role` and no creation time. The query was built at run time,
so nothing compared it with the schema. The error was replaced with a code
before anyone could log it, and the tests used a fake in place of the query.

## Fix

The query is a compile-time checked one in its own function: the team's owner,
else an admin, else any member. Every failure of the step is logged.

The failure had hidden a second fault. The step looked only for a channel named
"general", so a repaired query alone would have given each team of the older
service a second channel with everyone in it. Now any channel the whole team
joins counts. The older service also announces a team before it makes the
channel, so the step is no longer queued from that event. Teams made from the
account page and the owner panel queue it together with the team.

## Prior art

No earlier fix of a query that names a missing column was found.

## Lessons

- A runtime query has no check until it runs. Use the checked macros, and give a
  query a test against a real database, not only a fake of the trait around it.
- Log the cause where an error is turned into a code. A step that fails the same
  way forever should not need a code review to be found.
- Before repairing a step that never worked, list everything that queues it.
  Work it was wrongly asked to do starts happening too.
