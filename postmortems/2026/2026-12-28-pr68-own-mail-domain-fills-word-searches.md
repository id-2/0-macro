---
pr: 68
title: "fix(search): keep the searcher's own mail domain from filling word searches"
date: 2026-12-28
area: "search"
crates:
  - "opensearch_client"
  - "opensearch_types"
  - "search_service_core"
  - "search_service_inbound"
  - "email_db_client"
paths:
  - "crates/clients/vendors/opensearch_client/src/search/emails.rs"
  - "crates/clients/vendors/opensearch_client/src/search/emails/terms.rs"
  - "crates/clients/vendors/opensearch_client/src/search/unified.rs"
  - "crates/email/email_db_client/src/links/get.rs"
  - "crates/search/search_service/core/src/access.rs"
  - "crates/search/search_service/inbound/src/api/search/simple/filter.rs"
  - "crates/types/models/opensearch_types/src/search/unified.rs"
severity: user-facing
source: written
---

# fix(search): keep the searcher's own mail domain from filling word searches

[#68](https://github.com/rox-one/rox/pull/68).

## Symptom

Searching for the word in one's own mail domain (`example` for
`ana@example.com`) listed the newest mail, whatever it said. A document with
exactly that name was not on the first page. Excluding the word (`-example`)
hid all the mail.

## Root cause

A bare word matches a whole segment of any address on a message, and every
message in an inbox holds the inbox's own domain. The unified search sorts by
time alone, so those messages filled the pages ahead of older items that say the
word. `term_groups` kept words together to avoid this beside other words, but a
search of that word alone has nothing to narrow it.

## Fix

The search passes the domains of the inboxes the caller reads. A group of terms
made only of words of those domains no longer matches addresses by segment. It
still matches names, subjects, content and whole local parts (`example@…`). A
typed domain, `from:` and `to:` conditions, and the word beside another word
are unchanged.

## How it was found

A user report of poor results for one word, then code reading and a run against
a local OpenSearch with synthetic data: with 150 newer routine messages, none of
the 5 items that say the word was in the first 100 hits.

## Prevention

`content_search::own_domain` seeds that inbox and fails on the old query. Unit
tests cover which terms count as the domain's words.

## Prior art

None found.
