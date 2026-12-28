---
pr: 103
title: "fix(web): show database questions in the interface language"
date: 2026-12-28
area: "database-query"
crates:
  - "web"
paths:
  - "apps/web/src/features/database-query/answer-display.tsx"
  - "apps/web/src/features/database-query/components/query-chart.tsx"
  - "apps/web/src/features/database-query/components/query-database-picker.tsx"
  - "apps/web/src/features/database-query/components/sql-editor.tsx"
  - "apps/web/src/features/database-query/core/query-chart.ts"
  - "apps/web/src/features/database-query/core/query.ts"
  - "apps/web/src/features/database-query/core/question-examples.ts"
  - "apps/web/src/features/database-query/database-query.tsx"
  - "apps/web/src/features/database-query/queries/app-query-source.ts"
  - "apps/web/src/features/database-query/views/query-editor.tsx"
  - "apps/web/src/features/database-query/views/tool-query-results.tsx"
  - "apps/web/src/lib/i18n/locales/en/database-answers.ts"
  - "apps/web/src/lib/i18n/locales/ru/database-answers.ts"
severity: user-facing
source: written
---

# fix(web): show database questions in the interface language

## Symptom

In Russian, the default language, asking a question about a database mixed two
languages. The answer card was Russian. The question field and its examples,
the database picker, the SQL panel, the kind of chart, the row count in the
chat and every failure message were English.

## Root cause

The change that added the `databaseAnswers` messages (93d23f9a4e) covered the
answer card and the chart errors only. The rest of the feature kept literals,
several of them glued together from pieces. The tests hid it: they run in
Russian unless a file asks for English, and the ones for the editor found its
controls by English names because those names never changed with the language.

## Fix

All text of the feature comes from `databaseAnswers`, in English and Russian,
as whole sentences with placeholders and a plural for rows. The name of a
source chosen automatically still travels to the assistant in English; the
picker words its own. An unavailable database no longer lends its name slot to
an English notice. A failed request to the assistant used to show the
transport's words, such as "Internal server error"; it now shows a plain line.

## How it was found

Reading the merged changes for text that does not go through `t()`.

## Regression tests

`views/interface-language.test.tsx` renders the editor, the picker and a chat
answer in Russian and fails on any English word left in text, `aria-label`,
`title` or `placeholder`. `core/query.test.ts` does the same for every failure.
The feature's other tests now ask for English explicitly.

## Lessons

Earlier cases of the same kind: #1270, #1268, #1290 and #1105. Translate a
feature as a whole, including messages kept in `core/`, and test it in a
language other than English by looking for leftovers.

Not covered: a failure already on screen keeps its language until the next
question; the engine's own words stay in English when SQL is shown;
the titles of the database steps an assistant shows in a chat
(`DatabaseTools.tsx`), which belong to the chat's own untranslated steps.
