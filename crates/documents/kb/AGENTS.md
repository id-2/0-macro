# kb

## What it is

Knowledge Base (KB) Phase 1 domain service, outbound Postgres adapter, and Axum + MCP inbound adapters for Universal Inbox capture, full-text + vector `rank` search, Smart Groups, tagging, bidirectional `@links`, and `See Also` recommendations.

## Start here

- `core/src/models.rs`: Domain models, `rox://kb/<id>` URI helpers, and `KbError`.
- `core/src/extractor.rs`: Synchronous text extraction for `md`, `txt`, `pdf`, `png`, `eml`, and HTML clipper payloads.
- `core/src/service.rs`: Use-case orchestration, URI validation, and structured audit logging.
- `outbound/src/pg_kb_repo.rs`: Single-query search/Smart Group CTEs enforcing `entity_access`, `team_user`, and `comms_channel_participants`.
- `inbound/src/axum_router.rs` and `inbound/src/toolset.rs`: `/kb/v1` REST handlers and `kb_*` MCP tools.

## Scope

- Owns: `kb_databases`, `kb_group_meta`, `kb_record_meta`, Smart Group queries over `saved_view`, KB capture extraction, and `/kb/v1` + `kb_*` MCP adapters.
- Not here: Core document blob upload/S3 presigning (`crates/documents/documents`), Tag Set CRUD (`crates/databases/properties`), or Saved View reordering (`crates/databases/saved_views`).

## Boundaries

- Depends on: `rox_user_id`, `model_file_type`, `sqlx` (outbound only), `axum` / `ai_toolset` (inbound only).
- Used by: `services/document_storage_service`, `crates/ai/primitives/agent_tools`.

## Checks

- `cargo test -p kb_core -p kb_inbound -p kb_outbound --all-features`
- `SQLX_OFFLINE=true cargo check -p kb_core -p kb_inbound -p kb_outbound --all-features`

## Gotchas

- Canonical item links are `rox://kb/<document_id>` only; `x-devonthink*` and `x-rox://` are rejected.
- `search` and `run_smart_group` must execute in one SQL query with zero N+1 lookups.
- Unauthorized record/group/database/smart-group lookups return `KbError::NotFound` (`404`).

## Related

- Rules: `.agents/rules/rust/architecture.md` · Skills: `cloud-storage-hexagonal-architecture` · Docs: `docs/design/kb-phase1.md`
