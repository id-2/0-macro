---
pr: 34
title: "fix(agents): class the new SDK writes by type of action"
date: 2026-12-27
area: agents
crates:
  - "ai_toolset"
  - "agent_attribution"
  - "agent_harness_service"
paths:
  - "crates/ai/primitives/ai_toolset/src/action_policy/operations.rs"
  - "crates/ai/primitives/ai_toolset/src/action_policy/tools.rs"
  - "crates/types/models/agent_attribution/src/scope.rs"
  - "services/agent_harness_service/src/code_mode/test.rs"
severity: user-facing
source: written
---

## Symptom

Four tests that compare the SDK and the agent tools with the tables of action
types failed, so they no longer guarded the next route either. An agent could
be asked to approve a call to a new route and then be refused by it. Nothing
could be deleted or sent through the gap: the routes for layouts, import
rollback, task plans and evidence review refuse programs themselves.

## Root cause

Workspace layouts, mail import rollback, task plans, evidence review and the
extension draft tool each arrived in their own change. Each added SDK routes
or a tool without adding them to the tables that say what kind of action a
call is: `action_policy/operations.rs`, `action_policy/tools.rs`, `SENDS` and
`PERMANENT_DELETES`. The tests that compare those tables with the SDK did
report it, but the changes were merged while CI could not start.

## Fix

Every new route and the tool has a type of action. What the routes refuse to
programs is the owner's alone in the tables too: layouts, evidence review,
import rollback and confirming a routine's plan. Deleting a layout and rolling
back an import also count as permanent deletions, and reviewing evidence and
confirming a plan as sends, so an artifact page or a run that sends nothing is
stopped before the route is.

## How it was found

Review of merged changes, by running the four tests locally.

## Prevention

`every_sdk_write_has_a_type_of_action`, `every_registered_tool_has_a_type_of_action`,
`a_run_that_sends_nothing_is_refused_every_send_in_the_sdk` and
`an_artifact_page_deletes_nothing_for_good` cover each new route. Run them for
any change to `packages/sdk/specs` or to a toolset.

## Prior art

- No earlier postmortem covers these tables.
- `c684acd0d9` and `7a3925e2c5` added missing routes to the same tables and
  tests after merges.
- `5100589ec5` closed approval gaps with table entries and cases in
  `action_policy/test.rs`.
