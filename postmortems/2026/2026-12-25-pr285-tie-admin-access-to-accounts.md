---
pr: 285
title: "fix(auth): tie admin access to accounts and keep an owner who can sign in"
date: 2026-12-25
area: "auth"
crates:
  - "authentication_service"
paths:
  - "services/authentication_service/src/service/owner_admins.rs"
  - "services/authentication_service/src/api/owner.rs"
severity: user-facing
source: written
---

# fix(auth): tie admin access to accounts and keep an owner who can sign in

[#285](https://github.com/id-2/0-macro/pull/285).

## Symptom

An owner could give console access to a Rox address that nobody had claimed.
Whoever claimed that handle later became an administrator. Granting the
`admin` role to the only active owner also took the owner role away, although
the same person could not be revoked. The runbook said the console is closed
without `ROX_OWNER_ACCOUNT_ID`, which stopped being true when administrators
moved to a table.

## Root cause

Every request matched the stored address against the caller's handle, although
a grant can also be linked to an account. A Rox address is free to claim until
someone holds its handle, so an unlinked grant went to whoever claimed it. The
last owner check lived only in the revoke command, while a grant overwrites
the role of an existing row, and it counted owners nobody can sign in as.

## Fix

A linked grant admits only its account. An unlinked one admits only a caller
who signs in with that address, never one who claimed the handle. Granting
again keeps the account a live grant has, and the preview shows the account.
Revoking and demoting share a check that another owner would be admitted, with
its own message. Only confirmed sign-ups count. The runbook lists every way into the console
and how to close it.

## How it was found

Code review of the merged owner console.

## Prevention

Tests cover claiming a granted address, which account a grant links to, both
ways to lose the last owner, and admission before and after confirmation.

## Prior art

- `signup_confirmed` exists because an identity row can appear before sign-up
  completes: [#14896](https://github.com/macro-inc/macro/pull/14896).
- No earlier fix covers grants to unclaimed addresses or the last owner.
