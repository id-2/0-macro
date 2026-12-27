---
pr: 0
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

An artifact page that acts for its reader could delete a saved workspace layout
for good, though a page may delete nothing that has no trash. A run that is
allowed to send nothing could review a session's evidence. Four tests that
guard this failed, so nothing checked the next route either.

## Root cause

Workspace layouts, mail import rollback, task plans, evidence review and the
extension draft tool each arrived in their own change. Each added SDK routes
or a tool without adding them to the tables that say what kind of action a
call is: `action_policy/operations.rs`, `action_policy/tools.rs`, `SENDS` and
`PERMANENT_DELETES`. The tests that compare those tables with the SDK did
report it, but the changes were merged while CI could not start.

## Fix

Every new route and the tool has a type of action. Deleting a layout and
rolling back an import count as permanent deletions. Confirming a routine's
plan and reviewing evidence count as sends. Rolling back an import and
confirming a plan stay with the owner.

## How it was found

Review of merged changes, by running the four tests locally.

## Prevention

`every_sdk_write_has_a_type_of_action`, `every_registered_tool_has_a_type_of_action`,
`a_run_that_sends_nothing_is_refused_every_send_in_the_sdk` and
`an_artifact_page_deletes_nothing_for_good` cover each new route. Run them for
any change to `packages/sdk/specs` or to a toolset.
