---
pr: 86
title: "fix(search): index folders and missed events, and drop a deleted account's text"
date: 2026-12-28
area: "search"
crates:
  - "kb_core"
  - "kb_outbound"
  - "agent_tools"
  - "rox_db_client"
  - "authentication_service"
  - "document_storage_service"
  - "agent_harness_service"
  - "search_processing_service"
paths:
  - "Cargo.lock"
  - "crates/ai/primitives/agent_tools/Cargo.toml"
  - "crates/ai/primitives/agent_tools/src/build_context.rs"
  - "crates/ai/primitives/agent_tools/src/tool_context.rs"
  - "crates/documents/kb/core/src/ports.rs"
  - "crates/documents/kb/core/src/service.rs"
  - "crates/documents/kb/core/src/service/test.rs"
  - "crates/documents/kb/outbound/Cargo.toml"
  - "crates/documents/kb/outbound/src/folder_events.rs"
  - "crates/documents/kb/outbound/src/folder_events/test.rs"
  - "crates/documents/kb/outbound/src/lib.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/access.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/databases.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/records.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/test.rs"
  - "crates/rox_db/rox_db_client/src/user/delete_user_dss_items/delete_chats.rs"
  - "crates/rox_db/rox_db_client/src/user/delete_user_dss_items/test.rs"
  - "services/agent_harness_service/src/cognition/api/context/test.rs"
  - "services/agent_harness_service/src/cognition/server.rs"
  - "services/authentication_service/Cargo.toml"
  - "services/authentication_service/src/api/context.rs"
  - "services/authentication_service/src/server.rs"
  - "services/authentication_service/src/service/provisioning.rs"
  - "services/document_storage_service/Cargo.toml"
  - "services/document_storage_service/src/rpc.rs"
  - "services/document_storage_service/src/rpc/purge_events.rs"
  - "services/document_storage_service/src/rpc/purge_events/test.rs"
  - "services/document_storage_service/src/server.rs"
  - "services/search_processing_service/README.md"
  - "services/search_processing_service/src/inbound/kafka_consumer.rs"
  - "services/search_processing_service/src/inbound/kafka_consumer/test.rs"
severity: user-facing
source: written
---

# fix(search): index folders and missed events, and drop a deleted account's text

[#86](https://github.com/rox-one/rox/pull/86).

## Symptom

No folder made at sign-up, at team set-up or by the knowledge base was in
search. Some mail and calendar entries from a quiet period were missing too.
Search still held the names and text of items whose account had been deleted;
results drop a hit without a live row, so they were not shown.

## Root cause

- Search learns of a folder only from `project.created`. The provisioning worker
  and the knowledge base insert `"Project"` rows themselves and sent nothing.
- The consumer group started a partition without a committed offset at its end.
  A partition gets its first offset with its first event, so on a quiet one,
  everything published while no consumer ran was skipped, then expired.
- `delete_user_items` deleted the rows and stored files without a purge event.

## Fix

Provisioning and the knowledge base announce a folder once, after its commit and
only when the row is new. The group starts at the oldest retained record; upserts
reread their entity, so a replay is safe. The account deletion announces each
purged document, chat and folder. Rows that are already missing need one backfill.

## How it was found

Counting ids per kind in the database and in the index, then comparing the
topics' offsets with the group's.

## Prevention

Tests assert one `project.created` per provisioned folder and per knowledge base
folder, none on a repeat, the group's starting offset, and the purge events.
Uploaded files reach search through a separate path that this does not change.

## Prior art

None found.
