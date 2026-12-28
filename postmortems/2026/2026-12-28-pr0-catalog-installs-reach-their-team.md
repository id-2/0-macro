---
pr: 0
title: "fix(extensions): let catalog installs reach the team they are installed in"
date: 2026-12-28
area: extensions
crates:
  - "extensions"
paths:
  - "crates/extensions/extensions/src/domain/authority/capability.rs"
  - "crates/extensions/extensions/src/domain/authority/decide.rs"
  - "crates/extensions/extensions/src/compose/catalog_loader.rs"
severity: user-facing
source: written
---

## Symptom

Every read or write of a session, task or document by an extension installed
from the catalog was refused with `permission_denied`, in personal and in team
profiles. Consent and install succeeded, so the extension looked healthy.

## Root cause

A catalog release cannot know the team it will be installed in, so
`default_scope_for_capability` asked for `Scope::Team` with a nil id. The plan
copied that scope into the grant. `Scope::covers` compares it with the real team
of the object, which is never nil.

This did no harm while host calls only checked that some live grant for the
capability exists. It surfaced when every host call began to ask the broker
([#264](https://github.com/id-2/0-macro/pull/264)).

## Fix

The nil id has a name, `Scope::INSTALLED_TEAM`, and the broker resolves it from
the install when it decides. In a team profile it covers the objects of that
team. A personal profile has no team, so there it covers what the caller can
already open. Both match the consent text, "What you can already open in this
profile's team". The caller's own rights are still checked after the grant.

Stored grants work again without a migration or a new consent, and the
permission diff, which compares scopes as text, does not change.

The scopes that name one project or a list of items stay as they are: an empty
list or a nil project covers nothing.

## How it was found

By reviewing a change that put more calls behind the broker, then running a
catalog grant against it on a real database.

## Prevention

- Broker tests decide with the scope the catalog asks for, in both kinds of
  profile. Earlier tests wrote grants by hand with a real team or item id.
- A check that becomes stricter needs a test with data the product itself wrote.

## Prior art

None found for this cause. The nil id is as old as the catalog loader.
