---
pr: 33
title: "fix(email): send Rox mail again when its first answer was lost"
date: 2026-12-27
area: "email"
crates:
  - "email_service"
  - "email_core"
paths:
  - "services/email_service/src/outbound/scheduled_delivery.rs"
  - "crates/email/email/core/src/scheduled_delivery.rs"
severity: user-facing
source: written
---

# fix(email): send Rox mail again when its first answer was lost

[#33](https://github.com/rox-one/rox/pull/33).

## Symptom

If the mail provider timed out or answered with a server error while a letter from a `@rox.one` address was being sent, the letter stayed "unconfirmed" for ever. If the provider had not taken it, it was never sent.

## Root cause

An uncertain send is never repeated; it is looked up at the provider by its Message-ID. That is right for Gmail. Resend has no such lookup, so for `@rox.one` the lookup always answered "not found", every five minutes for a day, and then stopped.

## Fix

The worker submits the same request again under the same idempotency key. Resend answers a repeat of an accepted request with the first answer and sends nothing, and refuses the key for a different request. It keeps a key for 24 hours, so a letter is repeated only within 23 hours of its first submission. Any failure leaves it unconfirmed. The app no longer says that such a letter won't be sent again.

## How it was found

Code review of merged pull requests.

## Prevention

The port's documentation says when a submission may be repeated, and a test holds the time limit.

## Prior art

- `e03a08f1c4` made a recorded provider answer usable without a lookup and set the one-day window.
