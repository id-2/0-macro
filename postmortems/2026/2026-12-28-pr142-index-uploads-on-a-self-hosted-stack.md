---
pr: 142
title: "fix(search): index uploaded files on a self-hosted stack"
date: 2026-12-28
area: "search"
crates:
  - "document_storage_service_client"
  - "document_upload_finalizer_service"
  - "s3_key"
  - "search_upload_service"
paths:
  - ".github/workspace-dep-closures.json"
  - "Cargo.lock"
  - "crates/clients/services/document_storage_service_client/src/document.rs"
  - "crates/types/primitives/s3_key/src/document_key.rs"
  - "crates/types/primitives/s3_key/src/document_key/test.rs"
  - "docs/guides/production-rox-one.md"
  - "services/document_upload_finalizer_service/AGENTS.md"
  - "services/document_upload_finalizer_service/Cargo.toml"
  - "services/document_upload_finalizer_service/src/inbound/local_sqs.rs"
  - "services/document_upload_finalizer_service/src/outbound.rs"
  - "services/document_upload_finalizer_service/src/outbound/content_upload_relay.rs"
  - "services/document_upload_finalizer_service/src/outbound/content_upload_relay/test.rs"
  - "services/search_upload_service/src/handler.rs"
  - "services/search_upload_service/src/handler/test.rs"
severity: user-facing
source: written
---

# fix(search): index uploaded files on a self-hosted stack

[#142](https://github.com/rox-one/rox/pull/142).

## Symptom

On a self-hosted stack a file uploaded to Drive opened normally, but search
found it neither by name nor by content.

## Root cause

Search indexes an upload when document storage publishes the content upload
event. Only the `search_upload_handler` Lambda asks for that event, started by
the bucket's EventBridge rule. A self-hosted stack has no such Lambda, and
nothing else asked.

## Fix

The finalizer's queue worker, which only local and self-hosted stacks run,
relays each upload after it finalizes it. The Lambda adapter does not, so AWS
publishes one event as before. Both use one rule for which stored objects are a
document's content, `DocumentKey::is_content`. A relay that fails, or gets no
answer in 30 seconds, returns the message to the queue. Finalizing already
accepts a repeated message; a legacy Office file that is not converted yet is
queued for conversion again.

The worker now needs `DOCUMENT_STORAGE_SERVICE_AUTH_KEY` and does not start
without it. Both calls carry the trace on to document storage.

## How it was found

Comparing live documents with the index's entries, then tracing who sends the
content upload event.

## Prevention

Tests cover the relayed type and version, objects that are not content, a
document deleted meanwhile, a refused relay and one without an answer. The production guide lists the
new setting. Files uploaded earlier need the documents backfill.

## Prior art

- [#207](https://github.com/id-2/0-macro/pull/207): the same stack had no
  worker for Office uploads, for the same reason.
- `2026-12-12-pr1131-index-documents-whose-first-index-never-landed.md`: its
  missing-documents job repairs lost first indexes, on request.
