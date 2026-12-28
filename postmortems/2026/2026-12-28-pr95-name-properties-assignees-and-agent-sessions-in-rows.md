---
pr: 95
title: "fix(activity): name properties, assignees and agent sessions in rows"
date: 2026-12-28
area: "activity"
crates:
  - "web"
paths:
  - "apps/web/src/features/activity/components/action-phrase.tsx"
  - "apps/web/src/features/activity/components/activity-timeline-row.tsx"
  - "apps/web/src/features/activity/components/entity-mention.tsx"
  - "apps/web/src/features/activity/components/property-change.tsx"
  - "apps/web/src/features/activity/context/activity-context.test.tsx"
  - "apps/web/src/features/activity/context/activity-context.tsx"
  - "apps/web/src/features/activity/core/describe-action.test.ts"
  - "apps/web/src/features/activity/core/describe-action.ts"
  - "apps/web/src/features/activity/core/entity-type-label.ts"
  - "apps/web/src/features/activity/core/event.ts"
  - "apps/web/src/features/activity/primitives/actor-name.ts"
  - "apps/web/src/features/activity/primitives/property-value-label.test.ts"
  - "apps/web/src/features/activity/primitives/property-value-label.ts"
  - "apps/web/src/features/activity/queries/decode.test.ts"
  - "apps/web/src/features/activity/queries/decode.ts"
  - "apps/web/src/features/activity/queries/property-value.test.ts"
  - "apps/web/src/features/activity/views/activity-timeline-row.tsx"
  - "apps/web/src/features/activity/views/entity-activity-section.tsx"
  - "apps/web/src/features/activity/views/my-activity-view.tsx"
  - "apps/web/src/lib/i18n/locales/en.ts"
  - "apps/web/src/lib/i18n/locales/en/activity-you.ts"
  - "apps/web/src/lib/i18n/locales/en/activity.ts"
  - "apps/web/src/lib/i18n/locales/ru.ts"
  - "apps/web/src/lib/i18n/locales/ru/activity-you.ts"
  - "apps/web/src/lib/i18n/locales/ru/activity.ts"
  - "docs/agent-guide/activity.md"
  - "postmortems/2026/2026-12-28-pr95-name-properties-assignees-and-agent-sessions-in-rows.md"
severity: user-facing
source: written
---

# fix(activity): name properties, assignees and agent sessions in rows

[#95](https://github.com/rox-one/rox/pull/95).

## Symptom

Activity rows in Russian read `изменено Status`, `изменено Assignees на объект`
and `сессия агента (название недоступно)`, the viewer's own rows read
`Вы: изменено`, and on a phone the property name was cut to a few letters.

## Root cause

- Rows printed the definition's raw `displayName`, not `propertyDisplayName`.
- `propertyValueLabel` has no way to resolve an entity reference, so it said "an
  item". `propertyEntityReferences` was written for that and had no caller.
- `decodeEntityType` left `AGENT_SESSION` unsupported, and unsupported kinds have
  no display.
- One Russian phrase served every actor, so it could not agree with "you".
- The narrow line still held the property name next to the record, and the name
  was the first to shrink.

## Fix

Names go through `propertyDisplayName`; `createPropertyValueLabel` resolves
references through the activity context; agent sessions decode to their own kind
with a title from the session preview; `activityYou` messages hold the viewer's
words; a narrow feed lists the property's name under the line with its values.

## How it was found

A look at the page in a browser.

## Prevention

Tests for reference labels, session decoding and display, and the viewer's words
in Russian. The narrow layout has no automated test; it was checked in a browser
at 390px with sample rows.

## Prior art

- macro-inc/macro#13718, #13780, #13818: a narrow line needs values under it, and
  every width floor must be able to give way.
- macro-inc/macro#13767: CRM rows lost their names because the decoder read the
  type as unsupported.
- 35715db3ca: built-in property names are localized through `propertyDisplayName`.
