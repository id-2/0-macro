---
pr: 291
title: "fix(billing): give back a hold when the provider rate limits the call"
date: 2026-12-27
area: "billing"
crates:
  - "agent_harness_service"
paths:
  - "services/agent_harness_service/src/anthropic_gateway.rs"
  - "services/agent_harness_service/src/anthropic_gateway/held_send.rs"
  - "services/agent_harness_service/src/anthropic_gateway/test.rs"
  - "docs/runbooks/ai-quota-enforcement.md"
severity: user-facing
source: written
---

# fix(billing): give back a hold when the provider rate limits the call

[#291](https://github.com/id-2/0-macro/pull/291).

## Symptom

A sponsored call that the provider answered with 429 kept its whole reserved
bound, which became spend 15 minutes later. A few refusals in a row could use
up a small ceiling and pause the schedule without one answer.

## Root cause

The gateway treated every answer without usage as an unknown outcome. A 429 is
a refusal at a rate or spend limit, and no answer was generated for it.

## Fix

A 429 releases the hold before the caller gets the answer, so its retry finds
the room. A call that never went out still releases it too. Every other failure
keeps the hold, as the provider may have worked.

## How it was found

Listed as an open choice while checking how one sponsored call settles.

## Prevention

- `a_rate_limited_call_gives_its_hold_back`: the books, the trace, and a next
  call under a ceiling with room for one hold.
- `a_call_the_provider_fails_keeps_its_hold`: a 500 still keeps the hold.

## Prior art

- #276: release a hold when the caller hangs up before the call is sent.
