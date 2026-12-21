---
pr: 91
title: "fix(routines): keep sponsorship consent across sdk releases"
date: 2026-12-16
area: "routines"
crates:
  - "scheduled_action_core"
paths:
  - "crates/ai/routines/scheduled_action/core/src/code_check.rs"
  - "crates/ai/routines/scheduled_action/core/src/execution/test.rs"
  - "crates/ai/routines/scheduled_action/core/src/sponsorship.rs"
  - "crates/ai/routines/scheduled_action/core/src/sponsorship/test.rs"
severity: user-facing
source: written
---

# fix(routines): keep sponsorship consent across sdk releases

[#91](https://github.com/id-2/0-macro/pull/91).

## Symptom

Every SDK release paused every confirmed paid routine with code steps with
`scope_changed`, although the owner had changed nothing. Each owner had to
confirm consent again.

## Root cause

`compute_scope_digest` hashed the whole stored task, including `task.sdk`.
`PgCodeUpgrades::record_checked` rewrites `task.sdk` when a release leaves the
code type-checking, so the digest stopped matching the confirmed one.

## Fix

The digest leaves out `task.sdk`, as `same_task` already did. Consents
confirmed under the old digest stay accepted until the next release, since
terms rows are immutable and can't be re-stamped.

## How it was found

Code reading while tracing how paid routine steps are gated.

## Prevention

`confirmed_consent_survives_an_sdk_release` and
`an_sdk_release_after_queueing_keeps_consent_and_sends` fail when `task.sdk`
is hashed again.

## Prior art

None found.
