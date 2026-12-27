---
pr: 33
title: "fix(feed): sign posts and comments with the author's profile name"
date: 2026-12-27
area: "feed"
crates:
  - "complete_graph"
paths:
  - "crates/graphql/complete_graph/src/rox_feed.rs"
  - "crates/graphql/complete_graph/src/rox_feed/test.rs"
  - "static_assets/schema.graphql"
severity: user-facing
source: written
---

# fix(feed): sign posts and comments with the author's profile name

## Symptom

A signed-in user could publish a feed post or a comment under any name, another
person's or the product's own included. Every reader saw that name.

## Root cause

`createFeedPost` and `addFeedComment` stored the `authorName` the client sent,
and `createFeedPost` stored its `sourceName`. The author's id came from the
session, but the name next to it was never compared with the profile.

## Fix

The server signs with the caller's profile name, or the mailbox part of the
address when none is set, as channels do. A `user` post is labelled with the
same name. The input fields stay in the schema, ignored, because deployed
clients send them. Organization posts keep the label they were sent with: only
their author sees them. Posts and comments stored earlier keep their names.

## How it was found

Code reading while reviewing open changes, then reproduced by the new test. No
evidence of use was looked for in production data.

## Prevention

`posts_and_comments_are_signed_with_the_profile_name` sends another name through
the GraphQL schema to Postgres and reads the profile name back, for people with
a full name, one name part, no name and no profile.

## Prior art

- [#275](https://github.com/id-2/0-macro/pull/275): the feed trusted the source
  type the client sent. It closed that field and left the names.
