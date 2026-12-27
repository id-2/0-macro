---
pr: 34
title: "fix(agents): answer when a priced model is served by the Rox gateway"
date: 2026-12-27
area: "agents"
crates:
  - "agent_loop"
paths:
  - "crates/ai/primitives/agent_loop/src/agent_loop.rs"
  - "crates/ai/primitives/agent_loop/src/model/router.rs"
  - "crates/ai/primitives/agent_loop/src/model/metering_http/test/speed.rs"
severity: user-facing
source: written
---

# fix(agents): answer when a priced model is served by the Rox gateway

[#34](https://github.com/rox-one/rox/pull/34).

## Symptom

On a server configured with only the Rox gateway key, every personal bot
refused to answer.

## Root cause

The router falls back to the gateway's own model when no provider key exists
for the requested one. The session still set up per-call metering for the
requested model, so the model that answered did not match and the call was
refused.

## Fix

The session keeps the id of the model the router chose, and meters and records
usage under it.

## How it was found

A browser check of the merged batch with the production configuration.

## Prevention

`a_per_call_priced_model_served_by_the_rox_fallback_still_answers` sends a turn
for a priced model through the fallback and checks the answer.

## Prior art

None found.
