# extensions

## What it is

Rox extensions platform state: profiles, the install lifecycle (plan, apply,
cancel, recovery), the permission broker, consent and audit. Built-in packages
only (contract v0.1): install, update, rollback and disable move profile state
between at most two releases the build carries. Composed by
`document_storage_service` (management API) and `agent_harness_service` (tool
dispatch), both on the same Postgres.

## How it works

`plan(actor, profileId?, changes[])` resolves every change against the live
install and the catalog (`lifecycle::plan_step`), asks the broker for a policy
verdict and permission diff, and stores one `extension_operations` row in phase
`planned` with a SHA-256 digest over the plan. It writes no profile row.

`apply(actor, planId, digest)` runs in two transactions under
`pg_advisory_xact_lock` on the profile:

1. Claim: digest, expiry, access, profile revision and catalog sequence checks;
   phase `confirmed`. A refusal settles the row `refused` and audits a deny.
2. Run: every change re-planned against current state, the profile rows
   written, the consent redeemed and grants written by the broker, audit rows
   appended, then the activation hook and health check of each new generation.
   Commit sets `committed`, stores the `ApplyOutcome` and adds 1 to the profile
   revision.

A refusal or a failed activation drops the run transaction: every profile row,
grant and audit row of the run rolls back, so the profile equals its state
before (`restored`) without a compensation step. Contract phases `snapshotted`
to `health_checked` happen inside that transaction and are not stored. A claim
whose run never committed (crash, lost connection) stays `confirmed`;
`recover(max_age)` settles it `restored`.

Rollback restores the snapshot of the last update: settings, enabled parts,
grant set (`PermissionBroker::restore_grants`), package data rows (from
`extension_data_snapshots` when `dataVersion` changed) and the pinned version.
Disable flips `enabled`/`enabled_parts` and the generation; settings, grants and
package data stay. Remove writes a tombstone, revokes grants, keeps data.

## Start here

- `src/domain/service.rs`: the lifecycle service.
- `src/domain/lifecycle.rs`: the state machine as pure functions.
- `src/domain/ports.rs`: store, catalog, broker, audit, release host.
- `src/outbound/postgres.rs`: every query on the lifecycle tables.

## Scope

- Owns: `extension_profiles`, `extension_profile_selections`,
  `extension_installs`, `extension_install_settings`,
  `extension_install_snapshots`, `extension_operations`,
  `extension_shared_data`, `extension_user_data`, `extension_data_snapshots`.
- `domain::authority` owns grants, consents, team policies and the audit table.
- Not here: index and signature checks → `crates/extension_catalog`; package
  server code → `crates/extension_packages`; manifest types →
  `crates/extension_manifest`.

## Checks

- `cargo test -p extensions`

## Gotchas

- Broker and audit ports take the store transaction (`PgTx::connection`). Their
  writes must use it, or a refused apply leaves grants or audit rows behind.
- The store never writes `extension_installs.authority_epoch`; the broker does.
- `ReleaseHost::activate` runs before commit and must not route: routing follows
  the committed generation. After a failed or lost commit the service calls
  `deactivate` for every generation it activated.
- Never log a `UserId`: it carries an email. Its `Debug` prints `UserId(..)`.
- One change per package per plan; a plan holds at most 16 changes.

## Related

- Contract: `rox-extension contract v0.1`, sections 6 and 7 · Rules:
  `.agents/rules/rust/architecture.md`, `.agents/rules/rust/db.md`
