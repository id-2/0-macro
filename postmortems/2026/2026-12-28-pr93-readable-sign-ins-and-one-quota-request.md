---
pr: 93
title: "fix(settings): readable sign-ins, narrow-screen labels and one quota request"
date: 2026-12-28
area: "settings"
crates: []
paths:
  - "apps/web/src/features/settings/rox-account/AccountScopeContext.tsx"
  - "apps/web/src/features/settings/rox-account/SecurityDevices.tsx"
  - "apps/web/src/features/settings/rox-account/session-display.ts"
  - "apps/web/src/features/settings/context/mobile-settings.tsx"
  - "apps/web/src/features/settings/MobileSettings.tsx"
  - "apps/web/src/features/settings/Settings.tsx"
  - "apps/web/src/features/settings/TeamGeneral.tsx"
  - "apps/web/src/features/settings/primitives.tsx"
severity: user-facing
source: written
---

# fix(settings): readable sign-ins, narrow-screen labels and one quota request

[#93](https://github.com/rox-one/rox/pull/93).

## Symptom

- Active sessions showed the start of a user agent, English service labels and
  an ISO timestamp in a Russian interface.
- At 390 px two buttons ran past the right edge, and a link-sharing choice and
  the row for adding another mail account were cut.
- The settings overview asked for `/auth/account/quotas` 5 to 7 times when the
  server answered 503.
- On a phone a link to a settings section opened the page's first section.

## Root cause

- `SecurityDevices` rendered the wire values as they came. The auth service
  keeps 64 characters of the user agent, which ends before the browser's name.
- `SettingsSection` kept its actions from shrinking, the passkey row did not
  wrap, and `Tabs` and `IntegrationRow` truncated their labels.
- `useScopedQuery` started its request inside a tracked effect, so it followed
  every signal the request read, including the whole account identity. That is a
  new object each time a user or team query settles. A success came from the
  cache; a failure was asked again. An account change also asked twice, once for
  the new key and once for the new epoch.
- The phone sheet took only the page from the URL. Its section lived in a signal
  of its own that links could not set and that a new link did not clear.

## Fix

- `session-display.ts` names the browser and system, translates the service's
  fixed labels and formats dates in the interface language.
- Those rows wrap, and long titles take a second line.
- The request runs untracked, so only the owner, key, client, epoch and a manual
  refresh repeat it. A response that a newer request replaced is dropped. The
  account change is a computed, so the key and the epoch change together.
- The sheet's state holds the page and its section together, and a link sets both.

## How it was found

A browser check of the main branch against local servers.

## Prevention

A test counts the requests while the identity settles after a failure and across
an account change; it failed with three requests instead of one before the fix.
`mobile-settings.test.ts` covers the phone section.
`session-display.test.ts` covers the labels and dates. The narrow layout was
measured by hand at 390 px and has no automated check.

## Prior art

- [#45](https://github.com/rox-one/rox/pull/45) stopped the integrations page
  from refetching forever: also a request repeated by reactive state it read.
