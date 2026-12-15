---
pr: 55
title: "fix(agents): confirm selected model before first prompt"
date: 2026-12-14
area: "agents"
crates:
  - "web"
paths:
  - "apps/web/src/features/block-agent/context/configure-session-model.test.ts"
  - "apps/web/src/features/block-agent/context/configure-session-model.ts"
  - "apps/web/src/features/block-agent/context/pending-session.test.tsx"
  - "apps/web/src/features/block-agent/context/pending-session.ts"
  - "docs/agent-guide/ai-chat.md"
  - "docs/architecture/agent-effort.md"
  - "postmortems/2026/2026-12-14-pr55-confirm-selected-model-before-first-prompt.md"
severity: user-facing
source: written
---

# fix(agents): confirm selected model before first prompt

[#55](https://github.com/id-2/0-macro/pull/55).

## Symptom

A new conversation with an explicitly selected model could send its first prompt
before the runtime reported which model it would use. An accepted model control
could also let startup continue while runtime metadata still named another model.

## Root cause

The first-prompt-on-create optimization excluded effort and speed overrides but
included model overrides. Startup treated the requested model in the create
payload as confirmation, while the shared model configurator accepted a control
outcome without checking the resulting runtime model metadata.

## Fix

Keep an explicitly selected model's prompt out of the create request and hold
startup until runtime configuration is available. Confirm any needed model control
through its correlated outcome, then require matching runtime model metadata.
A rejection or mismatch preserves the draft and sends no first prompt. Sessions
without a model override retain the first-prompt-on-create optimization.

## How it was found

Code review of the model-selection and first-prompt delivery paths against their
documented startup contract. No production incident data was used.

## Prevention

The existing model-configuration suite covers accepted controls with missing or
different model metadata and matching metadata without control confirmation.
The existing pending-session suite covers delayed configuration and startup
failure with draft restoration and no first prompt delivered.

## Prior art

None found. Searched the repository's postmortems, available file history and
merged fix pull requests for model confirmation, first prompt, effort, fallback,
`setModel` and `configure-session-model`. The checkout's history was shallow;
before this fix, its postmortem directory contained only the format and template.
