# kb

## What it is

Knowledge Base (KB) domain service, outbound Postgres / S3 / embedding adapters, and Axum + MCP inbound adapters for Universal Inbox capture (original bytes kept in object storage), full-text + vector `rank` search, Smart Groups, Replicants, Smart Rules (on import, on tag, scheduled, manual), tagging, bidirectional `@links`, and `See Also` recommendations.

## Start here

- `core/src/models.rs`: Domain models, `rox://kb/<id>` URI helpers, and `KbError`.
- `core/src/extractor.rs`: Synchronous text extraction for `md`, `txt`, `pdf`, `png`, `eml`, and HTML clipper payloads.
- `core/src/service.rs`: Use-case orchestration, URI validation, and structured audit logging.
- `core/src/ports.rs`: `KbRepository`, `KbBlobStore`, and `KbEmbedder` ports; `testing` feature adds in-memory blob store and no-op embedder.
- `outbound/src/pg_kb_repo.rs`: Single-query search/Smart Group CTEs enforcing `entity_access`, `team_user`, and `comms_channel_participants`.
- `outbound/src/s3_blob_store.rs` (feature `s3`) and `outbound/src/model_embedder.rs`: capture blob storage and `text-embedding-3-small` record embeddings.
- `inbound/src/axum_router.rs` and `inbound/src/toolset.rs`: `/kb/v1` REST handlers and `kb_*` MCP tools.

## Scope

- Owns: `kb_databases`, `kb_group_meta`, `kb_record_meta`, `kb_record_groups` (Replicants), `kb_smart_rules`, Smart Group queries over `saved_view`, KB capture extraction, capture blob storage and embeddings, and `/kb/v1` + `kb_*` MCP adapters.
- Not here: Core document upload/S3 presigning (`crates/documents/documents`), Tag Set CRUD (`crates/databases/properties`), Saved View reordering (`crates/databases/saved_views`), or the scheduled-rule poller (`services/document_storage_service/src/kb_smart_rules.rs`).

## Boundaries

- Depends on: `rox_user_id`, `model_file_type`, `sqlx` / `aws-sdk-s3` / `embedding` (outbound only), `axum` / `ai_toolset` (inbound only).
- Used by: `services/document_storage_service`, `crates/ai/primitives/agent_tools`.

## Checks

- `cargo test -p kb_core -p kb_inbound -p kb_outbound --all-features`
- `SQLX_OFFLINE=true cargo check -p kb_core -p kb_inbound -p kb_outbound --all-features`

## Gotchas

- Canonical item links are `rox://kb/<document_id>` only; `x-devonthink*` and `x-rox://` are rejected.
- `search` and `run_smart_group` must execute in one SQL query with zero N+1 lookups.
- Unauthorized record/group/database/smart-group lookups return `KbError::NotFound` (`404`).
- Scheduled Smart Rules are claimed with `FOR UPDATE SKIP LOCKED`, so several service replicas never run one rule twice per interval.
- `run_routine` runs once per rule run with matches (not per record), as the rule's creator, via `KbRoutineRunner` (`kb_outbound::routine_runner`, feature `routines`). Failed starts go to `failedRoutineIds`; record actions stay applied.
- Only a rule's creator may switch on, or change the trigger, schedule, filter or actions of, a rule that runs routines (`KbSmartRule::redirects_routines`) or start them by a manual run; routines start only while the creator can edit the database.

## Related

- Rules: `.agents/rules/rust/architecture.md` · Skills: `cloud-storage-hexagonal-architecture` · Docs: `docs/design/kb-phase1.md`
