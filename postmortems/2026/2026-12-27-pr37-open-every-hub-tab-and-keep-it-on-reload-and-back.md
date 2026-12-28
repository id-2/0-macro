---
pr: 37
title: "fix(settings): open every hub tab, and keep it on reload and Back"
date: 2026-12-27
area: "settings"
crates:
  - "web"
paths:
  - "apps/web/src/components/app/split-layout/split-router/app-middleware.ts"
  - "apps/web/src/features/settings/Settings.tsx"
  - "apps/web/src/features/settings/variant-c/SettingsHubTabs.tsx"
  - "apps/web/src/features/settings/variant-c/hub-config.test.ts"
  - "apps/web/src/features/settings/variant-c/hub-config.ts"
  - "apps/web/src/features/settings/variant-c/hub-route.test.ts"
  - "apps/web/src/features/settings/variant-c/hub-route.ts"
  - "apps/web/src/lib/core/constant/SettingsState.test.tsx"
  - "apps/web/src/lib/core/constant/SettingsState.tsx"
  - "apps/web/src/routes/routes.ts"
  - "apps/web/tests/functional/settings-navigation.spec.ts"
  - "apps/web/tests/functional/settings-navigation/hub-tabs.html"
  - "apps/web/tests/functional/settings-navigation/hub-tabs.tsx"
  - "apps/web/tests/functional/vite.config.ts"
severity: user-facing
source: written
---

# fix(settings): open every hub tab, and keep it on reload and Back

[#37](https://github.com/rox-one/rox/pull/37).

## Symptom

Clicking most tabs inside a settings hub left the hub's default tab on screen.
A picked settings search result was not highlighted for the same sections.

## Root cause

A tab navigated to `/settings/<hub>?tab=<section>`, but the split router's
`resolvePath` reads only pane search (`s0.<namespace>.<field>`) from a path and
silently drops other keys. The in-memory override was compared with the hub's
default page, so it matched only for sections sharing that page.

## Fix

The path names the section's own settings page and the section sits in the
settings pane's search, built and read in `variant-c/hub-route.ts`. The override
is gone. Old `?tab=` links redirect.

## How it was found

User report, then code reading, confirmed by a test on the production route.

## Prevention

`hub-route.test.ts` opens every section of every hub through the production
route and middleware, then again from the resulting URL. One test pins that an
unprefixed query cannot carry a section. A browser test covers clicks and keys.

## Prior art

No earlier fix. macro-inc/macro#8077 keeps CRM tabs in namespaced pane search,
the pattern used here.
