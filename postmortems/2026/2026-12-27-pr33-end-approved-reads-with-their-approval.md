---
pr: 33
title: "fix(agents): end approved reads with their approval"
date: 2026-12-27
area: "agents"
crates:
  - "agent_object_access_core"
  - "agent_object_access_outbound"
paths:
  - "crates/ai/teammates/agent_object_access/core/src/policy.rs"
  - "crates/ai/teammates/agent_object_access/core/src/service.rs"
  - "crates/ai/teammates/agent_object_access/outbound/src/test/read_requested.rs"
  - "docs/design/agent-object-access.md"
severity: user-facing
source: written
---

# fix(agents): end approved reads with their approval

## Symptom

After a person approved one request of an agent, the agent could go on reading
that object once the approval was revoked, had expired, or its task was closed.
An approval that kept the content from outside models opened it to them as well.

## Root cause

A read through an approved request used the general check, which also counts the
agent's standing level. An agent nobody set a level for has `read_content` with
`external_model`, so the standing level always allowed the read. That level
covers only what is shared with the agent; this read opens objects that are not.

## Fix

`decide_approved` judges the read from grants for the task alone. The general
check is unchanged for the paths that verify a share first.

## How it was found

Code review of the release candidate, then a failing test on it.

## Prevention

`without_levels_only_the_approval_opens_an_object` reads as an agent without a
level. The earlier tests lowered both kinds first, which hid the default.

## Prior art

None found for this check.
