---
pr: 0
title: "fix(accounts): keep the last administrator's account open"
date: 2026-12-27
area: "accounts"
crates:
  - "authentication_service"
paths:
  - "services/authentication_service/src/api/owner.rs"
  - "services/authentication_service/src/api/user/delete_user.rs"
  - "services/authentication_service/src/service/account_lifecycle.rs"
  - "services/authentication_service/src/service/owner_admins/sources.rs"
  - "apps/web/src/features/settings/account-deletion-feedback.ts"
severity: user-facing
source: written
---

# fix(accounts): keep the last administrator's account open

## Symptom

The only person who could open the owner console could delete their account, and
after that nobody could open it. Nothing warned them.

## Root cause

The last-owner rule covered revoking and demoting a grant in the console, and it
counted rows of `owner_platform_admins`. The console also admits the account and
addresses set in the environment, which the rule did not see, and closing an
account did not ask the rule at all.

## Fix

`AdminSources` holds every source of access. The console's gate and the rule
both use it, and an account counts only if it can also sign in. Closing takes
the lock that console commands take, so two administrators who close at once
can't both pass. The last one gets `409 last_admin` and stays signed in. When
the sign-in was already deleted in FusionAuth, refusing would save nothing, so
the closure goes through and logs an error. That holds for a restored account
too: the delete webhook used to skip it, which left it active, and counted as an
administrator, with no way to sign in.

Not covered: changing the environment, changing a sign-in address, or releasing
a `@rox.one` handle can still remove the last way in.

## How it was found

Code review of the release candidate, then a failing test on it.

## Prevention

Tests close the last administrator through each source, with another
administrator who can't sign in, and with two closing at once. A new source has
to go into `AdminSources` to open the console, so the rule sees it.

## Prior art

- 2026-12-25-pr285: admin access was tied to accounts, but the rule still read
  only the table.
