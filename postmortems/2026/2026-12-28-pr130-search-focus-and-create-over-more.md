---
pr: 130
title: "fix(web): focus Search on a direct link and close More under the create window"
date: 2026-12-28
area: "search"
crates:
  - "web"
paths:
  - "apps/web/src/components/app/sidebar-next/more-menu.tsx"
  - "apps/web/src/features/next-soup/route-views.tsx"
severity: user-facing
source: written
---

# fix(web): focus Search on a direct link and close More under the create window

[#130](https://github.com/rox-one/rox/pull/130).

## Symptom

On a page opened at `/search` the field had no focus, so typed letters ran as
shortcuts and left the page. A create window opened with `C` while the sidebar's
More menu was open was drawn under that menu.

## Root cause

- Only the sidebar buttons asked Search for its focus. The route itself did not.
- A menu is layered above dialogs, for menus inside dialogs, and More stayed
  open when `C` opened the create window.

## Fix

The Search route asks for focus on mount when its split is active and it holds no
query, so going Back to results keeps the focus out of the field. More closes
when the create window opens. Labels that stayed English on Search, Recent and
empty properties now use the translations.

## How it was found

A browser pass over the built app.

## Prevention

No automated test: both need the whole app shell. The direct link, Back to
results, and More then `C` were checked in a browser with a mocked backend.

## Prior art

[#41](https://github.com/rox-one/rox/pull/41) fixed a picker that opened without
focus in its search field.
