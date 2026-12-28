---
pr: 128
title: "fix(auth): keep sign-in service answers out of logs and errors"
date: 2026-12-28
area: "auth"
crates:
  - "fusionauth"
  - "mcp_auth_proxy"
paths:
  - "crates/clients/vendors/fusionauth/AGENTS.md"
  - "crates/clients/vendors/fusionauth/src/error.rs"
  - "crates/clients/vendors/fusionauth/src/error/safe.rs"
  - "crates/clients/vendors/fusionauth/src/error/safe/test.rs"
  - "crates/clients/vendors/fusionauth/src/google.rs"
  - "crates/clients/vendors/fusionauth/src/google/oauth.rs"
  - "crates/clients/vendors/fusionauth/src/identity_provider/link.rs"
  - "crates/clients/vendors/fusionauth/src/identity_provider/lookup.rs"
  - "crates/clients/vendors/fusionauth/src/microsoft.rs"
  - "crates/clients/vendors/fusionauth/src/microsoft/oauth.rs"
  - "crates/clients/vendors/fusionauth/src/microsoft/runtime.rs"
  - "crates/clients/vendors/fusionauth/src/oauth.rs"
  - "crates/clients/vendors/fusionauth/src/oauth/test.rs"
  - "crates/clients/vendors/fusionauth/src/password.rs"
  - "postmortems/2026/2026-12-28-pr128-keep-sign-in-service-answers-out-of-logs-and-errors.md"
  - "services/mcp_auth_proxy_service/src/outbound/fusionauth/test.rs"
severity: internal
source: written
---

# fix(auth): keep sign-in service answers out of logs and errors

[#128](https://github.com/rox-one/rox/pull/128).

## Symptom

When FusionAuth, Google or Microsoft refused a request or answered in an
unexpected shape, the client's log events and error values could carry the
answer itself. An answer can hold values that don't belong in a log.

## Root cause

The client treated a provider's body as diagnostic text. `unexpected` logged it
and used it as the error message, the password calls logged it on two statuses,
and OAuth refusals kept the provider's free-text description. Reqwest and JSON
errors were logged as they were, and their text quotes the address or the value
they met.

## Fix

`error/safe.rs` is the one place that decides what may be kept: the HTTP status
and codes with a known shape (FusionAuth's field codes, OAuth's `error`,
`error_reason` and `error_subtype`). Transport and JSON errors are described by
kind and position. Callers still get the same error variants.

## How it was found

Reading the services' logs during a rehearsal on made-up data.

## Prevention

`no_answer_reaches_logs_or_errors_with_its_token` runs the client's calls
against refusals and misshapen answers holding a made-up token and email, and
checks the logs and the errors' `Display`, `Debug` and JSON. Putting the body
back in any of three places made it fail. The crate's `AGENTS.md` states the
rule.

## Prior art

- PR 682 (`2026-12-10-pr682-keep-email-addresses-out-of-authentication-service-spans-and-logs.md`)
  kept emails out of the authentication service's own spans; it did not cover
  this client.
- PR 218 (`2026-12-09-pr218-log-connector-error-description-and-uri.md`) logs a
  connector's description on purpose. This client drops it, because the
  provider's codes already name the cause.
