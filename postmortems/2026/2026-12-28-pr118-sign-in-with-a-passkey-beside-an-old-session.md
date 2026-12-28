---
pr: 118
title: "fix(auth): sign in with a passkey beside an old session cookie"
date: 2026-12-28
area: "auth"
crates:
  - "authentication_service"
paths:
  - "services/authentication_service/src/api/login/passkey.rs"
severity: user-facing
source: written
---

# fix(auth): sign in with a passkey beside an old session cookie

[#118](https://github.com/rox-one/rox/pull/118).

## Symptom

After the JWT signing key was replaced, everyone who had been signed in and had
a passkey could not sign in again. The emailed code was accepted, then "Use
passkey" answered "Your sign-in session expired", however often it was retried.
A browser without the old session cookie signed in normally.

## Root cause

`POST /login/passwordless/passkey/challenge` and `POST /login/passwordless/passkey`
read the caller through `OptionalMacroAuthorizationExtractor`, which admits a
request without a credential but answers 401 to one it can't verify. The browser
still sent its previous session's cookie, so the step was refused before the
registration session, the proof of the sign-in in progress, was looked at. The
page shows every 401 there as an expired sign-in session. An expired cookie
takes the same path without any key change.

## Fix

Both steps read the caller through `PasskeyCaller`: a session cookie refused
with 401 counts as no caller. Refused explicit credentials and unreadable
cookies are still answered 401, and other routes keep the shared extractor.
Without a caller, `register` still needs the registration session.

## How it was found

User report, then the same sign-in in Chromium with a virtual authenticator
before and after a key replacement.

## Prevention

`a_refused_session_cookie_does_not_block_a_passkey_step` fails if the caller
check refuses the cookie again, and
`both_registration_steps_read_the_caller_through_passkey_caller` stops compiling
if a step goes back to the shared extractor.
`refused_explicit_credentials_still_block_a_passkey_step` keeps it to cookies.
A key replacement is checked with a browser that was signed in before it.

## Prior art

- macro-inc/macro-internal#671 (refuse an access-token cookie that can't be
  read): made optional routes refuse junk cookies on purpose, so the shared
  extractor is left as it is.
