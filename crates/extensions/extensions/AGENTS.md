# extensions

Rox extensions platform state: profiles, install lifecycle (`plan`, `apply`,
`cancel`, `recover`), permission broker, consent, curator draft queue, and
audit. Composed by `document_storage_service` (HTTP management API) and
`agent_harness_service` (agent tool dispatch) over Postgres.

## Two-phase `apply` invariant

1. **Claim transaction (`pg_advisory_xact_lock` on profile):** checks digest,
   expiry, access, profile revision, and catalog sequence; marks operation
   `confirmed` (or `refused` + deny audit).
2. **Run transaction:** re-plans against live state, writes profile rows,
   redeems consent and writes grants via broker, appends audit rows, runs
   activation hook + health check, commits `ApplyOutcome`, and increments
   profile revision. Any failure rolls back the entire run transaction cleanly;
   interrupted `confirmed` rows settle to `restored` via `recover(max_age)`.

## Bot templates

A release with `botTemplate` in its manifest never becomes an install row.
Applying its `install` plan creates a bot of the person's own through
`BotTemplateInstaller` (`src/domain/bot_template.rs`) and records it in
`bot_template_origin`; each new plan makes another copy.

- The plan always needs consent, and `apply` refuses a program with
  `program_cannot_consent` even when the consent row exists.
- The bot is written in the bot service's own transaction, so a run that did
  not commit deletes it: `apply` at once, `recover` after a crash. Both use the
  operation id as the bot id.
- The origin keeps a digest per part. A part whose digest no longer matches was
  changed by the owner and is never preselected; a listed automation the bot
  lacks was deleted and is never offered again.

## Key paths & ownership

- `src/domain/{service,lifecycle,ports}.rs`: lifecycle service, pure state
  machine, and ports.
- `src/domain/authority/`: grants, consents, team policies, and audit journal.
- `src/compose/dispatch.rs`: the one dispatcher of package `agentTool`
  handlers. A tool is listed only with a handler and an allow-list entry
  (`<package>/<tool>`); the rest show as `handler_missing` in health.
- `src/inbound/agent_link.rs` and `src/outbound/agent_link.rs`: internal HTTP
  link (`/internal/extensions/agent`, internal key only). Document storage
  serves it; `agent_harness_service` uses the client. Every caller is a
  program, and a run is decided again on the server before the handler.
- `src/outbound/postgres.rs`: lifecycle queries (`extension_profiles`,
  `extension_installs`, `extension_operations`, `extension_*_data`).
- Sibling crates: `crates/extensions/extension_catalog` (signed index),
  `crates/extensions/extension_packages` (server handlers),
  `crates/extensions/extension_manifest` (manifest types).

## Gotchas

- Broker and audit ports MUST execute on the store's `PgTx::connection` so
  refused applies never leak grants or audit rows.
- Only the broker mutates `extension_installs.authority_epoch`.
- `ReleaseHost::activate` runs pre-commit and must not route traffic; failed or
  lost commits trigger `deactivate` for every activated generation.
- Never log `UserId` values (contains email). Max 16 changes per plan (1 per
  package). Run `cargo test -p extensions` after changes.
