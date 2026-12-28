---
pr: 133
title: "fix(agents): pass an answer to a bot's request on to its waiting turn"
date: 2026-12-28
area: "agents"
crates:
  - "agent_egress_core"
  - "agent_harness_service"
  - "agent_inmem_outbound"
  - "bots_core"
  - "bots_outbound"
paths:
  - ".sqlx/query-1b50f080a4cb56dc36e219dfae320800a498fb9a2bb774e0e13068ef9d26d87d.json"
  - "crates/ai/cloud_agents/bots/core/src/action_modes.rs"
  - "crates/ai/cloud_agents/bots/core/src/action_modes/ports.rs"
  - "crates/ai/cloud_agents/bots/inbound/src/action_modes/test.rs"
  - "crates/ai/cloud_agents/bots/outbound/src/action_modes/store.rs"
  - "crates/ai/cloud_agents/bots/outbound/src/action_modes/test.rs"
  - "crates/ai/sessions/agent_egress/core/src/approval.rs"
  - "crates/ai/sessions/agent_egress/core/src/approval/test.rs"
  - "crates/ai/sessions/agent_inmem/outbound/Cargo.toml"
  - "crates/ai/sessions/agent_inmem/outbound/src/approval_gate.rs"
  - "crates/ai/sessions/agent_inmem/outbound/src/approval_gate/bots.rs"
  - "crates/ai/sessions/agent_inmem/outbound/src/approval_gate/test.rs"
  - "docs/architecture/personal-bots.md"
  - "services/agent_harness_service/src/action_modes.rs"
  - "services/agent_harness_service/src/action_modes/test.rs"
  - "services/agent_harness_service/src/lib.rs"
severity: user-facing
source: written
---

# fix(agents): pass an answer to a bot's request on to its waiting turn

[#133](https://github.com/rox-one/rox/pull/133).

## Symptom

The owner approved or declined a personal bot's request in the bot's profile. The
request left the list, but the conversation went on waiting: the bot did nothing
and answered no further message until its question was answered again on the
session's page, or the bot was paused and resumed.

An approval given there and then declined on the session's page stayed good for a
day, so the next identical action ran without a question.

## Root cause

One question is stored twice: a row in `bot_action_requests`, which the profile
lists, and a held call in `agent_session_tool_approval`, which the turn waits on.
Answering the held call also updated the request. `ActionModes::answer_request`
updated only the request, and the held call was recorded under a random id, so
nothing could find it from there.

`answered` recorded a refusal only on a request that was still pending, so it left
an approval from the profile in place.

## Fix

The call is held under the request's id. `answer_request` passes the answer on
through the `HeldCalls` port, which resolves that held call and wakes the turn by
the existing signal, on any replica. The hold reads the request once more after it
is recorded, so an answer given in between is not missed, and then every 15 seconds,
so an answer that was recorded but not passed on still ends the hold. A call that
ends without the owner's yes takes back an approval that was not used.

## How it was found

Checking a personal bot on a local stack: approving in the profile answered 204,
the request read `approved`, and the turn stayed `blocked`.

## Prevention

- `an_answer_in_the_bots_profile_lets_its_turn_go_on` runs the gate, the action
  modes and both tables together. It times out when the port is not wired.
- `an_answer_to_the_request_reaches_the_call_that_waits`,
  `an_answer_given_before_the_call_waits_is_heard`,
  `an_answer_that_was_never_passed_on_is_caught_up_with` and
  `a_call_that_was_declined_ends_an_approval_of_its_request` cover the parts.

## Prior art

- `2026-12-14-pr1500-teammate-wake-passwords-approvals-handback.md`: an answer to
  an approval card did not wake a teammate, because the wake listened to messages
  only. The same pattern: an answer was stored where the waiter did not look.
- `2026-12-28-pr99-mount-bot-permission-routes-at-the-root.md`: until it, the
  profile's answers got 404, which hid this bug.
