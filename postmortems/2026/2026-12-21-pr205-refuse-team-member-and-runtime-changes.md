---
pr: 205
title: "fix(code-mode): refuse team member and runtime changes to runs that send nothing"
date: 2026-12-21
area: "code-mode"
crates:
  - "agent_attribution"
  - "agent_code_mode_core"
  - "agent_harness_service"
paths:
  - "crates/types/models/agent_attribution/src/scope.rs"
  - "services/agent_harness_service/src/code_mode/test.rs"
severity: internal
source: written
---

# fix(code-mode): refuse team member and runtime changes to runs that send nothing

[#205](https://github.com/id-2/0-macro/pull/205).

## Symptom

Code in an artifact's page, or in a run that may send nothing, could disable or
enable a teammate, change the runtimes a team may use, or change its computers
and agent teammates, if a team admin opened the page or started the run. No use
of this is known.

## Root cause

These runs are refused by a list of requests. The requests for disabling a
teammate, for runtime presets, for team computers and for agent teammates
joined the API without joining the list. A test looks for such operations by
words in their path, and its words covered none of these. It did fail over
other operations, but it needs the whole harness service to build and CI was
not running.

## Fix

All of these requests are on the list. The other operations the test named were read
and recorded as reviewed: their routes refuse programs, or reach nobody but the
person who started the run.

## How it was found

Running the harness service's tests on `main` by hand.

## Prevention

The test now treats any operation on team members, runtime presets, computers or
agent teammates as one that reaches someone else, so the next one fails by name
until it is classified.

## Prior art

- None found.
