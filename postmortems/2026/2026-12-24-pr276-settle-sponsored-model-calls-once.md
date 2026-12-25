---
pr: 276
title: "fix(billing): settle a sponsored model call once and trace who pays for it"
date: 2026-12-24
area: "billing"
crates:
  - "agent_harness_service"
  - "ai_usage_core"
  - "scheduled_action_core"
  - "hosted_runtimes_outbound"
paths:
  - "crates/ai/routines/scheduled_action/core/src/sponsorship.rs"
  - "crates/ai/routines/scheduled_action/core/src/sponsorship/test.rs"
  - "crates/ai/teammates/hosted_runtimes/outbound/src/pg/test.rs"
  - "crates/ai/teammates/hosted_runtimes/outbound/src/pg/test/lifecycle_scenario.rs"
  - "crates/ai/teammates/hosted_runtimes/outbound/src/pg/test/overcommit_scenario.rs"
  - "crates/billing/ai_usage/core/src/service.rs"
  - "docs/runbooks/ai-quota-enforcement.md"
  - "services/agent_harness_service/src/anthropic_gateway.rs"
  - "services/agent_harness_service/src/anthropic_gateway/held_send.rs"
  - "services/agent_harness_service/src/anthropic_gateway/test.rs"
severity: user-facing
source: written
---

# fix(billing): settle a sponsored model call once and trace who pays for it

[#276](https://github.com/id-2/0-macro/pull/276).

## Symptom

A schedule whose owner had just consented to pay for it was paused at its next
check, as if its actions had been edited. When a sponsored call did run, a
caller that hung up before it was sent still lost the whole reserved bound, and
the call's trace did not say who set it off, who paid, or how it settled.

## Root cause

- Confirming hashed the consent's start time to the nanosecond. Postgres keeps
  microseconds, so the digest recomputed from the stored terms never matched. A
  clock that ticks in microseconds hides this.
- The gateway released a hold only when the send itself failed to connect.
  Dropping the request between the reservation and the send skipped that code,
  and the hold expired into spend.
- The gateway recorded the terms version and membership generation on a span
  that did not declare them, so they were dropped.

## Fix

The digest counts the term to the microsecond. The reservation returns a guard
that gives the hold back if it is dropped before the send, and runs on its own
task so that hanging up while it commits is covered too. Once the request may
have gone out, the hold stays. The span declares and records the initiator,
entitlement, payer, hold and settlement.

## How it was found

Running one sponsored call from consent to settlement against Postgres with
synthetic balances. Earlier tests kept consents in memory, where a timestamp
keeps its nanoseconds.

## Prevention

- `a_consent_still_holds_once_its_term_is_read_back_from_the_store`.
- The gateway's `on_the_ledger` tests confirm, reserve and settle on Postgres:
  a sponsored call's trace, a replay, a refusal at the ceiling, a revoked
  consent, and a call cancelled before and after it is sent.
- `a_sponsored_call_hung_up_on_during_its_reservation_releases_its_hold`.

## Prior art

- #91: keep sponsorship consent across SDK releases. The same digest pausing
  consents nobody changed, from another field that moved after confirming.
- #161: spend on routine code only under the owner's consent.
- #165: ask the owner for consent when code turns out to spend.
