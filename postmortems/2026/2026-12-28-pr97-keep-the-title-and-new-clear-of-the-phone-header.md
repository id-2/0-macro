---
pr: 97
title: "fix(skills): keep the title and New clear of the phone header"
date: 2026-12-28
area: "skills"
crates:
  - "web"
paths:
  - "apps/web/src/features/skills/AGENTS.md"
  - "apps/web/src/features/skills/components/SkillCatalogPane.tsx"
  - "apps/web/src/features/skills/components/SkillInspectorPane.tsx"
  - "apps/web/src/features/skills/route-views.tsx"
  - "apps/web/src/features/skills/views/SkillsView.tsx"
  - "apps/web/src/features/skills/views/mobile/skills-view.tsx"
  - "apps/web/src/features/skills/views/shared/skills-workspace.tsx"
  - "apps/web/tests/functional/skills-mobile.spec.ts"
  - "apps/web/tests/functional/skills-mobile/fixture.tsx"
  - "apps/web/tests/functional/skills-mobile/index.html"
  - "apps/web/tests/functional/vite.config.ts"
  - "apps/web/tests/functional/whatsapp-linked/split-header-fixture.tsx"
  - "postmortems/2026/2026-12-28-pr97-keep-the-title-and-new-clear-of-the-phone-header.md"
  - "rules/ast-grep/tsx-no-device-composition.yml"
severity: user-facing
source: written
---

# fix(skills): keep the title and New clear of the phone header

[#97](https://github.com/rox-one/rox/pull/97).

## Symptom

At 390px on touch, the shell's Back covered the Skills title and New skill was
dimmed under the header. An open skill showed two Backs.

## Root cause

On touch the shell's header floats over the page. A view has to hand its title
and actions to that header and start its content below it. Skills drew its own
header at the top of the page in every layout, so the two overlapped.

## Fix

The view is split into desktop, mobile, and shared parts. The mobile one composes
`MobileHeader`, reserves `--mobile-content-inset-top` once, and claims Back with
`useSplitBackInterceptor`, so Back closes the open skill before it leaves Skills.

## How it was found

A browser pass over `main` at 390px. The redesign's own pass opened the view
without the shell around it, so nothing overlapped there.

## Prevention

`tests/functional/skills-mobile.spec.ts` opens Skills on a phone under a header
strip, with and without history. A view's phone check needs the shell's header.

## Prior art

None in `postmortems/`. Upstream pull requests 8766 and 10164 fixed the same
overlap in routines and linked chats; 7332 introduced the Back interceptor.
