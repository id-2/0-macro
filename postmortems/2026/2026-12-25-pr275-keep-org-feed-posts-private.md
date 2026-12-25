---
pr: 275
title: "fix(feed): keep organization posts private and refuse curated posts from users"
date: 2026-12-25
area: "feed"
crates:
  - "rox_feed"
  - "complete_graph"
paths:
  - "crates/rox_feed/src/lib.rs"
  - "crates/graphql/complete_graph/src/rox_feed.rs"
severity: user-facing
source: written
---

# fix(feed): keep organization posts private and refuse curated posts from users

[#275](https://github.com/id-2/0-macro/pull/275).

## Symptom

A post published for an organization was returned by `roxFeedItems` to every
caller of every organization, signed in or not. Any signed-in user could
publish a post marked `curated`, attach a `javascript:` or `data:` link, and
read database error text in the answers.

## Root cause

The feed stored the source type the client sent and used it only as a filter.
A post records its author but no organization, so nothing could check who
belongs to it, and the list left that check out instead of refusing. The
GraphQL route accepts anonymous requests, and the list resolver did not ask who
was calling. The only schema test covered comment privacy.

## Fix

`FeedItem::visible_to` decides who may see a post: an organization post stays
with its author until posts carry an organization. Listing, voting,
bookmarking, reading comments and commenting all apply it, and a hidden post
answers like a missing one. Listing requires sign-in. Users cannot publish
`curated` posts, links must parse as `http` or `https`, and database errors are
logged and answered with a fixed message.

## How it was found

Code reading while reviewing merged changes. No evidence of use was looked for
in production data.

## Prevention

The same visibility scenario runs against the in-memory service and Postgres,
through the GraphQL schema, for every operation that names a post.

## Prior art

- [macro-inc/macro#11400](https://github.com/macro-inc/macro/pull/11400): allow
  listed link schemes with a real URL parser, not a prefix check.
- `crates/graphql/graphql_properties/src/definitions.rs` (`catalog_read_error`):
  log the storage error and answer with a fixed `INTERNAL` message.
