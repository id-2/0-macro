---
pr: 124
title: "fix(shell): keep phone chrome and corner notices off the controls"
date: 2026-12-28
area: "shell"
crates:
  - "apps/web"
paths:
  - "apps/web/src/components/app/mobile/MobileEdgeFade.tsx"
  - "apps/web/src/components/app/mobile/use-mobile-nav.ts"
  - "apps/web/src/lib/core/component/Toast/composer-lift.ts"
  - "apps/web/src/lib/core/component/Toast/ToastRegion.tsx"
  - "apps/web/src/features/home/bento/HomeBentoView.tsx"
severity: user-facing
source: written
---

# fix(shell): keep phone chrome and corner notices off the controls

## Symptom

- On a phone, opening one of 13 sections from a direct link, or reloading it,
  left the app on the splash screen for good.
- The dock selected the bell while Home was open, and a tap on it did nothing
  useful there.
- The last card of Home and of Extensions ended under the dock.
- On desktop a reconnect notice covered the Send button of the composer below
  it.

## Root cause

A pane with its own Suspense boundary can be ready while the app around it
still loads. Its effects then run before the pane is in the document, where
floating-ui's `autoUpdate` calls `getComputedStyle` on a missing parent. The
error in an effect stopped the whole app.

The dock used one id, `home`, for both the Home page and Notifications. The
scrolling panes did not pad for the dock. Eight composers were marked with
`data-holds-prompts` so that notices would avoid them, and nothing read the
mark any more. Mail had marked its whole pane instead of its buttons.

## Fix

The header scrim follows its column once it is in the document, which its
ResizeObserver reports. The dock selects the bell only on Notifications. Home
and Extensions end above the dock. The desktop notice stack stands on a marked
composer under it, and the reach it publishes includes that lift. It follows
composers that grow or move, and ignores those of a tab left behind. Mail marks
the row that holds Send.

The scrim fix was merged ahead of the rest, in
[#99](https://github.com/rox-one/rox/pull/99).

## How it was found

A browser pass over every section at phone width, opening each by its address.
Navigation inside the app hid the crash, because the app was already loaded.

## Prevention

A browser test loads a pane that is ready before the app around it and fails on
any page error. Another clicks Send under a notice that stays open, after the
composer grows and after its tab is left and opened again. Unit tests
cover the dock's selection and the height of the lift.

## Prior art

- Panes pad by the dock's published inset:
  [#13773](https://github.com/macro-inc/macro/pull/13773).
- The bell is Notifications on touch:
  [#13262](https://github.com/macro-inc/macro/pull/13262).
- `data-holds-prompts` marks composers at the bottom:
  [#8735](https://github.com/macro-inc/macro/pull/8735).

[#124](https://github.com/rox-one/rox/pull/124).
