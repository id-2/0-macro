---
pr: 156
title: "fix(ai-editing): edit documents through the Rox gateway when its key is set"
date: 2026-12-28
area: "ai-editing"
crates:
  - "ai_editing_service"
  - "web"
paths:
  - "services/ai_editing_service/src/rox-gateway.ts"
  - "services/ai_editing_service/src/model-failure.ts"
  - "services/ai_editing_service/src/endpoints/edit.ts"
  - "services/ai_editing_service/src/env.ts"
  - "docker/ai-editing-worker.Dockerfile"
  - "apps/web/src/lib/service-clients/ai-editing-worker/client.ts"
  - "apps/web/src/features/block-md/queries/ai-edit.ts"
severity: user-facing
source: written
---

# fix(ai-editing): edit documents through the Rox gateway when its key is set

[#156](https://github.com/rox-one/rox/pull/156).

## Symptom

On a self-hosted server whose only AI key is the Rox gateway's, agents answered
but every AI edit of a document failed with a 502 and the text "AI edit failed".

## Root cause

The agent servers fall back to the Rox gateway when the vendor keys are
placeholders (`agent_loop`'s `model/router.rs`). The editing worker is a separate
runtime with its own provider table of four vendors, and it never learned about
the gateway. Its container's start command also passes on only the keys it names,
so setting `ROX_API_KEY` for the container would not have reached the worker.

## Fix

With `ROX_API_KEY` set, the worker runs every role of a document or spreadsheet
edit on the gateway; without it nothing changes. The start command passes the key
and the optional address on. Gateway calls have a time limit, and a model that
did not answer is reported as a 503 with a code, which the web app turns into a
sentence that says what to do. Canvas edits keep the vendors, because they send
images as tool results, which Chat Completions does not carry.

## How it was found

Checking the features of a self-hosted server after a release, then reading the
worker's provider table and start command.

## Prevention

`endpoints/edit.test.ts` and `rox-gateway.test.ts` run real edits over HTTP
against a local stand-in for the gateway: both modes, streaming, tool calls,
refusals, rate limits, redirects and timeouts, with no vendor key set.

## Prior art

- `2026-12-27-pr34-answer-when-the-gateway-serves-another-model.md`: the same
  gateway fallback in the agent servers.
- `2026-12-28-pr99-keep-ai-document-edits-on-the-deployment.md`: the web app sent
  edits to another deployment's worker instead of the server's own.
