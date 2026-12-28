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

## Key paths & ownership

- `src/domain/{service,lifecycle,ports}.rs`: lifecycle service, pure state
  machine, and ports.
- `src/domain/authority/`: grants, consents, team policies, and audit journal.
- `src/compose/dispatch.rs`: the one dispatcher of package `agentTool`
  handlers. A tool is listed only with a handler and an allow-list entry
  (`<package>/<tool>`); the rest show as `handler_missing` in health.
- `ReadExtension` accepts the optional `agent_tools` section to read manifest
  tool documentation for the installed version (or current version for an
  uninstalled package). This is separate from the caller's live tool listing;
  missing release metadata is `null`, known releases without tools are `[]`.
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
- Personal bots: [rules](../../../docs/architecture/personal-bots.md).
- Never log `UserId` values (contains email). Max 16 changes per plan (1 per
  package). Run `cargo test -p extensions` after changes.
