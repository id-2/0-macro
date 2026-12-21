---
pr: 161
title: "fix(routines): spend on routine code only under the owner's consent"
date: 2026-12-21
area: "routines"
crates:
  - "ai_admission"
  - "ai_billing_outbound"
  - "scheduled_action_core"
  - "scheduled_action_outbound"
  - "code_execution_outbound"
  - "agent_harness_core"
  - "import_core"
  - "email_reply_writer_core"
paths:
  - "crates/billing/ai_admission/src/routine.rs"
  - "crates/ai/routines/scheduled_action/core/src/sponsorship.rs"
  - "crates/ai/routines/scheduled_action/core/src/code_check.rs"
  - "crates/ai/code_mode/code_execution/outbound/src/deno/check.rs"
  - "packages/code-mode-sdk/scripts/paid.ts"
severity: user-facing
source: written
---

# fix(routines): spend on routine code only under the owner's consent

[#161](https://github.com/id-2/0-macro/pull/161).

## Symptom

A routine's code step could spend its owner's AI allowance without the owner
ever being asked, when the paid call was not written the way the gate expected.

## Root cause

The gate decided which steps are paid by searching their text for names such as
the AI namespace. A renamed variable, a method taken off its object or an entity
method that calls AI inside got past it. The gate was also the only check:
billing admission, which sees every paid call, did not know the caller was a
routine.

## Fix

The TypeScript compiler finds paid steps: the SDK build derives the methods that
reach a paid operation and emits its declarations without them, and a step that
checks only against the full set is paid. Admission refuses a routine run that
has no live consent. The run is carried to admission by work that outlives its
request or crosses to another service.

## How it was found

Reading the gate while looking for calls it would miss. Independent reviews then
found work that lost the routine run before admission: import batches, draft
jobs, draft replies, compaction and edits of queued prompts.

## Prevention

- A new operation that can answer 402 fails `paid.test.ts` until it is
  classified.
- `pg_admission_service` can't be built without saying how consents are read.
- Tests cover each path that hands routine work to another task or service. A
  new one still has to capture the attribution itself; nothing enforces that.

## Prior art

- #91: keep a routine's consent across SDK releases.
- #76: detect aliased AI calls in the sponsorship gate.
