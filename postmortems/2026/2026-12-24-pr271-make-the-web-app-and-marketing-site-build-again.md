---
pr: 271
title: "fix(web): make the web app and marketing site build again"
date: 2026-12-24
area: "web"
crates:
  - "@coparse/web"
  - "@rox-one/website"
paths:
  - "apps/marketing/src/features/marketing/components/email/EmailProvidersGraphic.tsx"
  - "apps/web/src/components/app/section-quick-bar/SectionQuickBar.tsx"
  - "apps/web/src/components/app/sidebar-next/top-nav-bar.tsx"
  - "apps/web/src/components/app/sidebar-next/use-sidebar-prefs.ts"
  - "apps/web/src/features/home/home-view.tsx"
  - "apps/web/src/features/home/queries/home-bento-query.ts"
  - "apps/web/src/features/settings/TeamSidebarAction.tsx"
  - "apps/web/src/lib/service-clients/service-scheduled-action/openapi.json"
severity: user-facing
source: written
---

# fix(web): make the web app and marketing site build again

[#271](https://github.com/id-2/0-macro/pull/271).

## Symptom

`tsc` failed in `apps/web`, and `bun run build` failed in `apps/marketing`.
With the interface overhaul on, as it is by default, Home and the top
navigation bar would throw when they rendered. Home could no longer be hidden
or moved in the sidebar.

## Root cause

The interface overhaul was written against interfaces that had changed. Home
imported a module that does not exist, sent its feed query in a shape the feed
hook no longer takes, and called `.filter` on the result object, whose items
are under `entities`. The top bar called `useNavigationUnread()`'s result as a
function; it is an object with `has` and `count`. The same change restored the
old rule that pins Home to the top of the sidebar, which #13931 had removed.

The generated scheduled-action client was not regenerated when agent steps
gained `tools`. An upstream merge brought back a marketing component that
upstream had deleted, without the stylesheet it imports.

CI was not running, so nothing stopped these changes from merging.

## Fix

Home builds its feed input with `soupInputFromQuery`, reads `entities`, opens
rows through the shared list opener, and starts a session with the agent's bot
id. The top bar uses `has` and `count`. The sidebar no longer treats Home
specially. The scheduled-action client is regenerated and the unused marketing
component is deleted.

## How it was found

Running `tsc` and the unit tests on `main` while reviewing merged changes.

## Prevention

`tsc` fails on every type error here, and the sidebar customization tests fail
when Home is pinned; both already existed but did not run. The sidebar tests
that the overhaul left with stale expectations are updated. Tests that expect
English labels still fail, because the interface now defaults to Russian; that
is a separate change.

## Prior art

None found. #13931 is the change whose behavior the overhaul reverted.
