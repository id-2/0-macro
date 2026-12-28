---
pr: 116
title: "fix(billing): size a sponsored call's hold by its request"
date: 2026-12-28
area: "billing"
crates:
  - "agent_harness_service"
paths:
  - "services/agent_harness_service/src/anthropic_gateway.rs"
  - "services/agent_harness_service/src/anthropic_gateway/cost_bound.rs"
  - "docs/runbooks/ai-quota-enforcement.md"
severity: user-facing
source: written
---

# fix(billing): size a sponsored call's hold by its request

## Symptom

A routine run by an agent teammate on any model but Haiku was refused at its
first model call and then paused with "ceiling reached", though nothing had
been spent. The suggested ceiling of 5 dollars was smaller than one call's
hold: about 5.3 dollars on Sonnet 5.5 and 10.5 on Opus 5.5 for an answer of
32,000 tokens. A higher ceiling could never be spent to its last hold.

## Root cause

Before each call the gateway reserves the most it can cost. It priced the
model's whole input of 1,000,000 tokens three times, as uncached, as read from
the cache and as written to it, and the answer twice, as output and as
reasoning. A token is billed in only one of those ways, and a request of a few
hundred kilobytes can't hold a million tokens.

## Fix

`cost_bound` prices the input once, at the dearest of its three rates, and the
answer once. The input is bounded by the request's bytes, as a token stands for
at least one byte, plus a fixed allowance for the prompt the provider adds and
for screen notices, which are claimed after the hold. A request with a field or
content block that may make the provider read more than was sent keeps the
model's whole input as its bound.

## How it was tested

- `an_ordinary_turn_on_a_large_model_fits_the_default_ceiling`: under half the
  ceiling now, over twice the ceiling by the old formula.
- `the_bound_covers_a_token_for_every_byte_at_the_dearest_rate` and
  `what_the_provider_may_expand_is_bounded_by_the_models_input` keep the bound
  from falling below what a call can cost.
- The gateway's sponsored tests on Postgres run with the new amounts.

## Prevention

The earlier tests priced holds at Haiku's rates only, where the hold fits the
default ceiling. The new test uses a large model's rates and
`DEFAULT_SUGGESTED_CEILING_MICRO_USD`.

## Prior art

- `2026-12-27-pr291-release-hold-on-rate-limit.md`: whole bounds that turned
  into spend paused schedules with small ceilings. That fix gives back proven
  refusals; this one makes the bound itself realistic.
- `2026-12-24-pr276-settle-sponsored-model-calls-once.md`: every hold settles
  once, which this change leaves as it was.
