---
pr: 267
title: "fix(search): delete by query in requests the HTTP client can read"
date: 2026-12-24
area: "search"
crates:
  - "opensearch_client"
paths:
  - "crates/clients/vendors/opensearch_client/src/block.rs"
  - "crates/clients/vendors/opensearch_client/src/delete/by_query.rs"
  - "crates/clients/vendors/opensearch_client/src/delete/by_query/test.rs"
  - "crates/clients/vendors/opensearch_client/src/delete/channel.rs"
  - "crates/clients/vendors/opensearch_client/src/delete/document.rs"
  - "crates/clients/vendors/opensearch_client/src/delete/email.rs"
  - "crates/clients/vendors/opensearch_client/src/delete/mod.rs"
  - "crates/clients/vendors/opensearch_client/tests/content_search/large_deletes.rs"
  - "crates/clients/vendors/opensearch_client/tests/content_search/main.rs"
severity: internal
source: written
---

# fix(search): delete by query in requests the HTTP client can read

[#267](https://github.com/id-2/0-macro/pull/267).

## Symptom

A delete-by-query over tens of thousands of documents failed with `message head
is too large`, although OpenSearch had deleted them.

## Root cause

OpenSearch 3.5 adds about two `TASK_RESOURCE_USAGE` response headers for every
1,000 documents a delete-by-query goes through. hyper accepts at most 100
headers over HTTP/1, so the response to a large delete could not be read. The
`opensearch` crate builds its own HTTP client and offers no way to raise that.

## Fix

Every delete that waits for its answer goes through `delete::by_query`, which
deletes at most 10,000 documents per request and repeats until a request falls
short. Later requests search again, so an owner's document chunks are deleted
before the parents that name the owner.

## How it was found

A benchmark that removed its 100,000 seeded blocks. Counting response headers
by delete size on a local OpenSearch 3.5 showed the growth.

## Prevention

`tests/content_search/large_deletes.rs` deletes 60,000 documents, which fails
without the fix, and an owner's document of 10,500 chunks. CI's OpenSearch step
runs both.

## Prior art

None found in the postmortems. The inbox delete in `delete/email.rs` already
runs as a background task, whose response does not grow.
