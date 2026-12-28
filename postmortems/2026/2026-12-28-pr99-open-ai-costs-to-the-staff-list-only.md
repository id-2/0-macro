---
pr: 99
title: "fix(usage): open AI costs and prices to the staff list only"
date: 2026-12-28
area: billing
crates:
  - ai_usage_core
  - agent_harness_service
paths:
  - "crates/billing/ai_usage/core/src/service.rs"
  - "services/agent_harness_service/src/lib.rs"
severity: user-facing
source: written
---

# A first-party address was enough to change model prices

## What broke

`POST /ai-cost/usage` and `POST /ai-cost/pricing` accepted anyone whose user id
ended in `@rox.one`. In this product that domain belongs to customers' mailboxes
too, and any future service account there would have been able to read every
person's AI costs and to change the prices those costs are computed from.

Sign-up refuses first-party addresses today, so no way for an outsider to use
this was found. That refusal was the only thing in the way.

A report about chosen people also wrote their addresses to the request's trace.

The managed staff list could not have been used in its place: the service with
these routes never loaded it. For the same reason real staff were refused the
staff-only coding agent there.

## Root cause

The check came from upstream, where the domain belongs to employees only. The
rebrand changed the domain and kept the meaning. The change that introduced the
staff list replaced the other domain checks and missed this one.

## Fix

Both operations ask the managed staff list. The agent service loads the list at
startup, as the authentication service does. If loading fails, the list stays as
`ROX_STAFF_USER_IDS` set it, which is empty by default, so everyone is refused.
Traces no longer carry the report's filters.

Nothing in the product adds a person to `staff_roles`, so until a row is added
both operations refuse everyone. The bot spend line of the owner panel reads the
same report and shows an error, before this change too: the owner is a separate
right, which these routes do not know.

## Prior art

- `bdbb6fafef` introduced the staff list and moved the other checks to it.
- [Admin access tied to accounts](2026-12-25-pr285-tie-admin-access-to-accounts.md):
  rights matched by a claimable address go to whoever claims it.
- [Sandboxed coder held to staff](2026-12-10-pr664-hold-the-sandboxed-coder-to-macro-staff-on-every-open-path.md):
  the agent service already depended on the list it did not load.

## Lessons

- A renamed domain can change what a check means. Review such checks one by one.
- The list is read once, at startup. A new or withdrawn staff role takes effect
  after both services restart.
- The email service also reads the list and does not load it. It only decides
  about extra staff notifications there, so it was left as it is.
