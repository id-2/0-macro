# skills_registry

## What it is

Standalone Skills registry domain service, outbound Postgres adapter, and Axum + MCP inbound adapters for starter, personal, team, and extension skills with append-only SHA-256 revisions, runtime enable/disable toggles, digest-pinned target bindings, and durable session load/unload state.

## Start here

- `core/src/models.rs`: Domain models, SHA-256 revision helpers, and `SkillRegistryError`.
- `core/src/starter_catalog.rs`: Built-in first-party starter skill definitions and deterministic revisions.
- `core/src/service.rs`: Use-case orchestration, fork workflow, digest verification, and session fold.
- `outbound/src/pg_skills_repo.rs`: Runtime `sqlx::query` PostgreSQL persistence over `skills`, `skill_revisions`, `skill_installations`, `skill_bindings`, and `skill_session_journal`.
- `outbound/src/shared_skills.rs`: Skills the platform owner gives everyone, written in the caller's transaction.
- `inbound/src/axum_router.rs` and `inbound/src/toolset.rs`: `/skills/v1` REST handlers and `skills_*` MCP tools.

## Boundaries

- Depends on: `rox_user_id`, `sqlx` (outbound only), `axum` / `ai_toolset` (inbound only).
- Used by: `services/document_storage_service`, `services/authentication_service` (owner console), `crates/ai/primitives/agent_tools`.

## Checks

- `SQLX_OFFLINE=true cargo test -p skills_registry_core -p skills_registry_inbound -p skills_registry_outbound --all-features`
- `SQLX_OFFLINE=true cargo check -p skills_registry_core -p skills_registry_inbound -p skills_registry_outbound --all-features`

## Gotchas

- `skill_revisions` rows are immutable and append-only; updates to skill content always append `revision_number + 1` with a verified `content_sha256`.
- `system` and `extension` skills cannot be edited or archived in place; callers customize them by forking into `personal` or `team` scope.
