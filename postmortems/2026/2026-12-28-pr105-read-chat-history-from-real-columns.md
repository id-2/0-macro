---
pr: 105
title: "fix(chat): read chat history from the columns that exist"
date: 2026-12-28
area: chat
crates:
  - rox_db_client
paths:
  - crates/rox_db/rox_db_client/src/chat_history.rs
severity: user-facing
source: written
---

# Reading a chat's history always failed

## What broke

`GET /chats/history/{chat_id}` and `POST /chats/history_batch_messages` answered
404 "Failed to retrieve chat history" for every chat, so `chat.history()` in the
SDK never returned anything. The web app does not call either route.

## Root cause

Both queries were built at run time and had three mistakes the schema would have
shown:

- `"Chat".title` does not exist. The column is `name`.
- `"ChatAttachment"."attachmentId"` was replaced by `entity_id` in migration
  `20260430120001`.
- `"ChatMessage"."createdAt"` has no time zone, and the row type asked for one.

A lint bans runtime queries. An `#[allow]` marked "legacy code" silenced it here,
so the column change went through without anyone seeing these two.

The grouping code had a fault of its own: two messages with the same text and
time were merged into one, and chats came back in random order.

## Fix

Both queries are compile-time checked, return one row per message with its
attachments, and order messages by time and id. Chats keep the order of their
first message.

## Prior art

No earlier fix of a query that names a missing column was found.

## Lessons

- All 951 runtime queries with literal text in services and crates were prepared
  against the current schema. These two and one in team provisioning were the
  only ones that name a missing column. Queries built from pieces were not covered.
- An `#[allow]` on the runtime-query lint should say what checks the query instead.
