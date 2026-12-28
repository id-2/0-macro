---
pr: 143
title: "fix(auth): return sign-in to the page or app that asked, pair only on confirmation"
date: 2026-12-28
area: "auth"
crates:
  - "web"
  - "authentication_service"
  - "macrod_cli"
paths:
  - "apps/web/src/lib/core/auth/sign-in-path.ts"
  - "apps/web/src/lib/core/auth/desktop-app-link.ts"
  - "apps/web/src/features/auth/useSsoLogin.ts"
  - "apps/web/src/features/onboarding/create-app-onboarding-context.ts"
  - "apps/web/src/features/local-runtime/queries/setup-capabilities.ts"
  - "apps/web/src/lib/tauri/pairing-confirmation.ts"
  - "services/authentication_service/src/api/login/sso.rs"
  - "crates/ai/roxd/default.macrod.toml"
severity: user-facing
source: written
---

# fix(auth): return sign-in to the page or app that asked, pair only on confirmation

[#143](https://github.com/rox-one/rox/pull/143).

## Symptom

Browser sign-in never came back to the desktop app. A signed-out visitor who
opened a computer's pairing link landed on Home without it. The desktop app
connected the computer to whichever account was signed in, without a question.
The first local agent could not be created, and RoxD could not reach the app
with its default settings.

## Root cause

- The rebrand changed the scheme the desktop builds register to `rox`, but the
  callbacks and the server's list of allowed return addresses kept `macro`.
- Each way into sign-in built its own URL, and most left the page out. Where
  the page was sent, the sign-in service's second URL decode cut it at the
  first `&`.
- Onboarding read a user query that had not started yet as "signed out", and
  sent a browser's first account back to a bare sign-in page.
- The pairing approver answered every pairing the bundled daemon opened.
- `create agent` sent the harness as `macrod`; the service stores and accepts
  `roxd`.
- RoxD's defaults named hosts the app is not served from.

## Fix

`desktopAppLink` builds every desktop callback on `rox`, and the service allows
it next to `macro`, which phones and older desktop builds use. `signInPath`
carries the current page for every entry, encoded to survive both decodes.
Onboarding waits for the user query. The pairing question names the account,
only its buttons answer it, and the approval checks the account again. The
harness name comes from one constant, and RoxD defaults to `app.rox.one`.
Pairing codes are redacted from reported addresses, because a code is enough
to take the computer until it expires.

## How it was found

Walking sign-up, sign-in and pairing on an isolated local stack with made-up
accounts, then a security review and a code review of the diff.

## Prevention

Unit tests pin the desktop scheme, the return page through a double decode, the
pending user query, the pairing question (decline, account change, repeated
answer) and the redaction. Nothing yet checks the desktop return on a real
operating system.

## Prior art

- [#422](2026-12-09-pr422-restore-guided-local-agents-setup-with-the-bundled-macrod.md) restored the bundled daemon's
  setup and with it the approval without a question.
- [#1231](2026-12-12-pr1231-keep-polling-a-pairing-through-network-blips.md) kept a pairing alive
  through network errors.
- [#1207](2026-12-12-pr1207-link-mentions-in-emails-and-event-descriptions-and-copied-tasks-views-to-the-web-origin.md) fixed links built from the
  wrong web origin.
