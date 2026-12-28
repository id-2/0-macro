---
pr: 57
title: "fix(web): show inset focus rings in their own color"
date: 2026-12-27
area: "web"
crates:
  - "web"
  - "marketing"
paths:
  - "apps/marketing/src/styles/site-ui.css"
  - "apps/web/src/index.css"
  - "checks/checks/python/theme_color_names.py"
  - "checks/tests/test_theme_color_names.py"
severity: user-facing
source: written
---

# fix(web): show inset focus rings in their own color

[#57](https://github.com/rox-one/rox/pull/57).

## Symptom

Controls styled `focus-visible:ring-inset focus-visible:ring-accent` showed no
ring when focused from the keyboard.

## Root cause

`@theme` declared `--color-inset`. Tailwind makes every theme color a value of
`ring-*`, so `ring-inset` set both the ring's position and its color. That rule
sorts after `ring-accent`, and the ring took the color of the surface under it.

## Fix

The variable moved out of `@theme`. Only `bg-inset` reaches it, through
`--background-color-inset`, read where it is used so layers still change it.

## How it was found

Code reading while checking keyboard focus, then confirmed in Chromium with the
compiled stylesheet: the focused control's shadow had the background's color.

## Prevention

`checks/checks/python/theme_color_names.py` fails when a theme color is named
`inset` in either stylesheet.

## Prior art

None found.
