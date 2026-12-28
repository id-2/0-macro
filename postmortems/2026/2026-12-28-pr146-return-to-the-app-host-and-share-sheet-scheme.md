---
pr: 146
title: "fix(auth): return to app.rox.one in production, open the app from the iOS share sheet"
date: 2026-12-28
area: "auth"
crates:
  - "authentication_service"
  - "web"
paths:
  - "services/authentication_service/src/api/login/sso.rs"
  - "services/authentication_service/src/api/utils.rs"
  - "apps/web/tauri/src-tauri/gen/apple/ShareExtension/ShareViewController.swift"
severity: user-facing
source: written
---

# fix(auth): return to app.rox.one in production, open the app from the iOS share sheet

[#146](https://github.com/rox-one/rox/pull/146).

## Symptom

Sharing a file to the iOS app would not open it. A service running with
`ENVIRONMENT=production` would answer 400 to provider sign-in started on
`app.rox.one`, and send a sign-in without a return page to a missing page.

## Root cause

The rename changed the scheme the app registers to `rox`, and the app moved to
its own host. The scheme in the share extension and the host list and default
page in the authentication service are written by hand and stayed behind.

## Fix

The extension opens `rox://share`. The service allows exactly
`https://app.rox.one` and uses its `/app` as the production default.

## How it was found

Code reading while checking which scheme each app returns to after sign-in. The
live deployment runs in local mode with its own origin, so it did not show the
second one.

## Prevention

`app-schemes.test.ts` fails when the extension or a desktop link uses a scheme
the app does not register. The service's tests list `app.rox.one` and refuse
look-alike hosts. Opening the app from the share sheet still needs a check on a
phone.

## Prior art

- [#143](2026-12-28-pr143-return-sign-in-to-the-page-or-app-that-asked.md) fixed the
  same leftover scheme for desktop sign-in.
- [#99](2026-12-27-pr99-rename-names-inside-patterns.md): host patterns without
  the `app.` host, from the same rename.
- `b67694378a` (#5568) made the callback check `original_url` as well as the
  start of sign-in; both use the one list changed here.
