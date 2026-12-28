---
pr: 0
title: "fix(release): keep AI document edits on the deployment"
date: 2026-12-28
area: "release"
crates:
  - "rox-automation"
paths:
  - "docs/guides/production-rox-one.md"
  - "tooling/rox-automation/rox_automation/frontend_build.py"
  - "tooling/rox-automation/tests/test_rox_automation.py"
severity: user-facing
source: written
---

# fix(release): keep AI document edits on the deployment

[#0](https://github.com/macro-inc/macro/pull/0).

## Symptom

A site built by the release command sends AI edits of a document, with the
request text and a document permission token, to a hosted development worker
instead of the deployment's own editing worker.

## Root cause

The web client uses `VITE_AI_EDITING_WORKER_URL` and otherwise falls back to a
hosted worker chosen by build mode. The stack's own static build sets the
variable to `/ai-editing`, which its proxy routes to the local worker. The
release command lists its build variables separately and left this one out.

## Fix

`_build_environment` sets `VITE_AI_EDITING_WORKER_URL=/ai-editing`.

## How it was found

Reading the addresses written in a built bundle, then tracing each one to the
code that uses it. Opening the site's sections had shown no outside request,
because this address is used only when someone edits a document with AI.

## Prevention

A unit test pins the variable in the release build environment.

## Prior art

- [#62](https://github.com/id-2/0-macro/pull/62) added the release command and
  its list of build variables. No earlier fix of this address was found.
