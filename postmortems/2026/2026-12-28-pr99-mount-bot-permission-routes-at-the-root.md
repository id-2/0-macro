---
pr: 99
title: "fix(bots): serve bot permission routes at their own address"
date: 2026-12-28
area: agents
crates:
  - agent_harness_service
paths:
  - "services/agent_harness_service/src/api.rs"
  - "services/agent_harness_service/src/lib.rs"
severity: user-facing
source: written
---

# A bot's owner could not answer its requests or change its rights

## What broke

`/bots/{bot_id}/action-requests`, `/external-actions`, `/action-modes` and
`/action-grants` answered 404. The web app, the OpenAPI description and the SDK
all call these addresses, so the activity and permissions parts of a bot's
profile could not load or save anything.

## Root cause

The router with these routes was merged into the router that answers held tool
calls. That one is mounted under `/agent-sessions`, so the bot routes were
served at `/agent-sessions/bots/...`. The router's own tests called it directly
and never saw the prefix.

## Fix

The bot routes have their own place in the service's API and mount at the root.
Tool call answers stay under `/agent-sessions`. A test covers both addresses,
with and without the gateway prefix.

## Lessons

- A router that carries full paths must not be merged into a nested one.
- Test the address a client calls, after mounting, as well as the router alone.
