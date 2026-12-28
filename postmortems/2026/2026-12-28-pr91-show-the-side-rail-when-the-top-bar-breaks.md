---
pr: 91
title: "fix(navigation): show the side rail when the top bar breaks"
date: 2026-12-28
area: "navigation"
crates:
  - "@coparse/web"
paths:
  - "apps/web/src/components/app/Layout.tsx"
  - "apps/web/src/components/app/sidebar-next/navigation-layout.tsx"
  - "apps/web/tests/functional/app-navigation.spec.ts"
  - "apps/web/tests/functional/app-navigation/fixture.tsx"
severity: user-facing
source: written
---

# fix(navigation): show the side rail when the top bar breaks

[#91](https://github.com/rox-one/rox/pull/91).

## Symptom

Choosing the top navigation bar in the settings replaced the app with "i is not
a function". Every later load showed the same error page.

## Root cause

The top bar called the result of `useNavigationUnread()` as a function; it is an
object. That was already fixed by the change under Prior art, but the released
build predates it. The error reached the root because nothing closer caught it,
and the chosen position is saved on the device, so each load repeated the crash
with the settings out of reach.

## Fix

`NavigationLayout` wraps the top bar in an error boundary. When the bar throws,
the error is reported and the side rail replaces it, so the settings stay
reachable. The saved position is kept, and the next load tries the bar again.

## How it was found

A user report, reproduced on the released build with the saved position.

## Prevention

Browser tests open the navigation in both positions and all five densities, and
check that a top bar that throws leaves the rail and the page.

## Prior art

- [2026-12-24, pr271](2026-12-24-pr271-make-the-web-app-and-marketing-site-build-again.md):
  fixed the wrong call itself. Lesson: type checks did not run, so it shipped.
