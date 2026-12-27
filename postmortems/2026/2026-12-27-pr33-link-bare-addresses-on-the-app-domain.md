---
pr: 33
title: "fix(markdown): link bare addresses on the app domain"
date: 2026-12-27
area: "markdown"
crates:
  - "lexical-core"
  - "web"
paths:
  - "packages/lexical-core/utils/auto-link.ts"
  - "apps/web/src/lib/core/component/LexicalMarkdown/plugins/links/linksPlugin.test.ts"
severity: user-facing
source: written
---

# fix(markdown): link bare addresses on the app domain

## Symptom

An address on the app's own domain written without `https://`
(`app.rox.one/meet/...`) stayed plain text in messages, chat, email drafts,
imported markdown, and calendar descriptions.

## Root cause

`common-tlds` matching links a bare host only when its ending is on a fixed
list. The rebrand moved the app from a `.com` domain, which was on the list, to
a `.one` domain, which was not. The list names endings rather than the domain,
so the rebrand had nothing in it to rename.

## Fix

`one` joins the list. Every editor, the markdown importer, and calendar
descriptions share it. A sentence with a missing space before "one" now links
those two words, as one ending in "me" or "us" already did.

## How it was found

Reading the calendar description sanitizer during a review of merged changes.

## Prevention

`linksPlugin.test.ts` matches a bare address on the app domain. After a domain
change, check lists that depend on the domain's ending, not only its name.

## Prior art

No earlier fix for a missing ending. The list came with the `common-tlds` mode
(upstream #4202) and moved to the shared package in upstream #8601.
