---
pr: 99
title: "fix(teams): treat Rox mail addresses as a shared domain again"
date: 2026-12-27
area: "teams"
crates:
  - "generic_email_domains"
  - "teams_core"
  - "onboarding_core"
paths:
  - "crates/email/generic_email_domains/src/lib.rs"
  - "crates/accounts/teams/core/src/model/test.rs"
  - "crates/accounts/onboarding/core/src/service/test.rs"
severity: user-facing
source: written
---

## Symptom

Anyone can get an address at the Rox mail domain, yet onboarding offered it as
a team's own domain, and channels treated everyone on it as colleagues. The
same happened for `rogers.com`, a public provider: a team there could claim the
domain and admit every new account on it.

## Root cause

`GENERIC_EMAIL_DOMAINS` is searched with a binary search, which needs a sorted
list. The Rox domain was added one line too early, before `rogers.com`, and the
search then found neither. Two other tests still described the Rox domain as a
company's own, left from before every account received an address there, so the
test suite contradicted itself and the failing sort test went unnoticed.

## Fix

The entry is in its sorted place. The two stale tests now expect a shared
domain.

## How it was found

A team creation test failed while merged changes were being checked together.
Looking up every entry of the list then showed the second missed domain.

## Prevention

`list_is_sorted_and_lowercase` already rejects this order; it had not been run
since the change, because no checks started on the repository. All tests of the
rule now agree.

## Prior art

- `2026-12-10-pr662-refuse-domain-auto-join-at-a-generic-email-provider.md`:
  refuses to admit people by a shared domain and relies on this list.
