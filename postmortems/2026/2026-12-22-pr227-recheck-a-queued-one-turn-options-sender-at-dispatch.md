---
pr: 227
title: "fix(agents): recheck a queued one-turn option's sender at dispatch"
date: 2026-12-22
area: "agents"
crates:
  - "agent_harness"
  - "agent_inmem"
  - "web"
paths:
  - "apps/web/src/features/agents-view/components/ChatComposer.test.tsx"
  - "apps/web/src/features/agents-view/components/ChatComposer.tsx"
  - "apps/web/src/features/block-agent/component/AgentComposer.test.tsx"
  - "crates/ai/sessions/agent_harness/core/src/queue/test.rs"
  - "crates/ai/sessions/agent_harness/core/src/service/admission.rs"
  - "crates/ai/sessions/agent_harness/core/src/service/queue.rs"
  - "crates/ai/sessions/agent_harness/core/src/service/test.rs"
  - "crates/ai/sessions/agent_harness/core/src/service/test/turn_options.rs"
  - "crates/ai/sessions/agent_inmem/core/src/agent/test.rs"
  - "postmortems/2026/2026-12-22-pr227-recheck-a-queued-one-turn-options-sender-at-dispatch.md"
severity: user-facing
source: written
---

# fix(agents): recheck a queued one-turn option's sender at dispatch

[#227](https://github.com/id-2/0-macro/pull/227).

## Symptom

No user report. A stored queued prompt carrying one-turn options from a
program acting for the session owner would have run with them, and a send
that failed after the composer switched sessions turned "Think harder" back on
in the new session.

## Root cause

Acceptance (`authorize_runtime`) refused one-turn options unless a person typed
the prompt into the session, but dispatch rechecked only `runtime_refusal`
(owner and agent kind). In the composer, the failed-send callback restored the
option unconditionally.

## Fix

Dispatch calls `dispatch_refusal`, which also requires the entry's
`direct_prompter()` for prompts with one-turn options. The composer restores
the option only if it is still on the session the message was sent in.

## How it was found

Writing isolation tests for the option, plus an independent review of them.

## Prevention

Service tests for acceptance and dispatch refusal of stored rows, queue
round-trip tests, in-process agent tests for concurrent prompts, cancellation
and model change, and composer tests for session switch, tabs and stop.

## Prior art

- #151 added the option; #216 added restoring it on a failed send.
