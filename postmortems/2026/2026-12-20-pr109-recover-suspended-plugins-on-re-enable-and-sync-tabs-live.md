---
pr: 109
title: "fix(extensions): recover suspended plugins on re-enable and sync tabs live"
date: 2026-12-20
area: "extensions"
crates:
  - "web"
paths:
  - "apps/web/src/features/extensions/components/package-sections.tsx"
  - "apps/web/src/features/extensions/extensions-settings-tab.tsx"
  - "apps/web/src/features/extensions/primitives/screen.ts"
  - "apps/web/src/features/extensions/queries/source.test.ts"
  - "apps/web/src/features/extensions/queries/source.ts"
  - "apps/web/src/features/extensions/route-views.tsx"
  - "apps/web/src/features/extensions/views/extensions-view.tsx"
  - "apps/web/src/features/extensions/views/mobile/extensions-view.tsx"
  - "apps/web/src/features/extensions/views/shared/package-body.tsx"
  - "apps/web/src/lib/extension-host/core/rules.ts"
  - "apps/web/src/lib/extension-host/core/types.ts"
  - "apps/web/src/lib/extension-host/extension-host.tsx"
  - "apps/web/src/lib/extension-host/primitives/card-answers.ts"
  - "apps/web/src/lib/extension-host/primitives/host.test.tsx"
  - "apps/web/src/lib/extension-host/primitives/host.ts"
  - "apps/web/src/lib/extension-host/primitives/registration.ts"
  - "apps/web/src/lib/queries/extensions/effective-set.test.ts"
  - "apps/web/src/lib/queries/extensions/effective-set.ts"
  - "apps/web/src/lib/queries/extensions/queries.ts"
  - "apps/web/src/lib/queries/extensions/types.ts"
  - "postmortems/2026/2026-12-20-pr109-recover-suspended-plugins-on-re-enable-and-sync-tabs-live.md"
severity: user-facing
source: written
---

# fix(extensions): recover suspended plugins on re-enable and sync tabs live

[#109](https://github.com/id-2/0-macro/pull/109).

## Symptom

An extension that hit five runtime errors within 60 seconds entered `suspended`
and could not be reactivated by disabling and re-enabling it without a full page
reload. Contribution-level `platforms` and `enabledParts` were not filtered on
web registration, and extension toggles in another tab or agent turn waited up
to five minutes to take effect.

## Root cause

`disable(id, 'error-limit', 'suspended')` removed `id` from `records` while
leaving `healthState[id].state` as `suspended`, and `applySet` only walked
`records` when handling disabled packages, so `healthState[id]` stayed
`suspended` across disable/re-enable transitions. `registerManifestRows` did not
gate contributions by `contribution.platforms` or `enabledParts`, and
`invalidateExtensionState` invalidated only the current tab's TanStack Query
cache.

## Fix

Clear `suspended` health state in `applySet` when a package is disabled or
updates version, reset error state cleanly in `host.resume(id)`, and wire retry
and recheck hooks in the Extensions UI. Filter registrations and runtime lookups
through `isContributionEnabled`, re-registering when `enabledParts` changes, and
broadcast effective-set invalidations over
`BroadcastChannel('rox:extensions-effective')` as well as when active agent
turns settle.

## How it was found

Code audit of extension-host runtime hot-load, suspension recovery, and
effective-set caching.

## Prevention

Added unit tests in `apps/web/src/lib/extension-host/primitives/host.test.tsx`,
`apps/web/src/lib/queries/extensions/effective-set.test.ts`, and
`apps/web/src/features/extensions/queries/source.test.ts` covering runtime
disable/re-enable recovery, `host.resume(id)`, dynamic `enabledParts` and
`contribution.platforms` filtering, and cross-tab `BroadcastChannel`
invalidation.

## Prior art

None found.
