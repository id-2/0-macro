---
pr: 99
title: "fix(rebrand): rename hosts and packages written inside patterns"
date: 2026-12-27
area: rebrand
crates:
  - "rox_rebrand"
  - "lexical-core"
  - "teammate"
  - "macro-box"
  - "xtask_workflows"
paths:
  - "tooling/rox_rebrand/apply.py"
  - "packages/lexical-core/nodes/BookingLinkMentionNode.ts"
  - "packages/lexical-core/transformers/video.ts"
  - "packages/teammate/behavior/agent/guards/browser.ts"
  - "nix/macro-box/_agent-runtime.nix"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/scripts/agent_runtime_pack.sh"
severity: user-facing
source: written
---

## Symptom

- A pasted booking link stayed plain text, and a booking link in a saved
  document lost its meeting type and opened the whole profile.
- An uploaded video in a saved document opened as a link instead of a player.
- The guard that keeps an agent's own scripts off its browser didn't recognize
  an import of the browser package.
- The hosted agent runtime could not be packed: the build copied packages into
  a directory it had not made, and the manifest read package files from the
  old one.
- Links from pull requests to agent sessions on the app's own host were not
  recognized, and the website's check for assets loaded from the app never
  matched.

## Root cause

The rebrand engine renames `macro.com` and `@macro-inc/`. In a pattern the dot
or the slash is escaped (`macro\.com`, `@macro-inc\/`), and scripts name the
package scope as a directory without a slash after it. The engine skipped all
of these, so the code around each pattern used the new names and the pattern
the old ones. It also read files by extension, so scripts without one (the
agent's start script among them), `*.Dockerfile` and `bun.lock` kept the old
scope. Two patterns also listed hosts without `app.`, where the app runs.

Tests caught some of it. They were red on the main branch and nobody saw it,
because CI could not start.

## Fix

The engine renames the domain with any number of backslashes before the dot
and the scope wherever it stands alone, and reads the files it used to skip
for these two names only. Other people's names and recorded traffic stay, and
so do links to sessions on the former domain in older pull requests. The booking and
session patterns accept the app's host. The product demo on the website again
says "sign-in" where a sync had brought back a claim of SSO support that the
product doesn't have.

## How it was found

Seven failing website tests, then a search for the escaped forms.

## Prevention

`test_names_written_inside_patterns_are_renamed` covers each form in the
engine and `test_scripts_without_an_extension_and_lockfiles_follow_the_packages`
each kind of file, so the daily sync can't bring them back, and
`python3 tooling/rox_rebrand/apply.py --check` now fails on them. Booking links
have tests of their own.

## Prior art

- `postmortems/2026/2026-12-21-pr206-restore-deploy-workflow-inputs-and-ci-fixes.md`:
  tests of the starter agent kept old package names after the rename.
- `e0cddec1af`: icon imports through an alias kept the old file names. It was
  fixed in the engine as well.
- `d2e68adc6d`: the engine renamed a name that belongs to someone else.
