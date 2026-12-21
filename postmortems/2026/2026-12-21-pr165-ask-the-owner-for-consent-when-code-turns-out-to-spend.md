---
pr: 165
title: "fix(routines): ask the owner for consent when code turns out to spend"
date: 2026-12-21
area: "routines"
crates:
  - "ai_admission"
  - "routine_program"
  - "scheduled_action_core"
  - "scheduled_action_outbound"
paths:
  - "crates/ai/routines/scheduled_action/core/src/sponsorship.rs"
  - "crates/ai/routines/scheduled_action/core/src/code_check.rs"
  - "crates/ai/routines/scheduled_action/outbound/src/pg_code_upgrades.rs"
  - "crates/billing/ai_admission/src/routine.rs"
severity: user-facing
source: written
---

# fix(routines): ask the owner for consent when code turns out to spend

[#165](https://github.com/id-2/0-macro/pull/165).

## Symptom

A routine whose code hid a paid call from its check, for example behind a type
cast, was refused each time it ran. Its page showed no way to consent, so the
owner could not get it working without rewriting the code.

## Root cause

The page asks for consent only when the stored check says that a step is paid.
Admission saw the real call and refused it, but nothing told the check it had
been wrong.

## Fix

The refusal records the step as paid and pauses the routine. The page then shows
the same request for consent as for a step the check found itself. A routine its
owner changed meanwhile is left alone, and a revoked consent stays revoked.

## How it was found

Following what an owner sees after the refusal that #161 added.

## Prevention

`an_owner_is_asked_to_consent_to_a_paid_call_the_check_missed` follows a hidden
call from the refusal to the consent that lets it run.
`a_refused_step_is_stored_as_paid_and_pauses_the_schedule` does the same against
Postgres.

## Prior art

- #161: spend on routine code only under the owner's consent.
