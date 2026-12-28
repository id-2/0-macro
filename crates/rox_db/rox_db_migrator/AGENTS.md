# rox_db_migrator

Exposes RoxDB's embedded SQLx migrator (`ROX_DB_MIGRATIONS`) without pulling
in the database client, and tests migration sequencing and atomicity. Migration
files belong in `../rox_db_client/migrations/`; see the [database
guide](../../../docs/development/database.md).

## Checks

- `just rust-test -p rox_db_migrator` with a local database.

## Gotchas

- Test task-dependency migration backfill with dense sources, inter-phase legacy writes and contention retries (`src/test/task_dependencies.rs`).
- Document runtime CALLs to temporary procedures absent from the final compiler schema; keep ordinary fixture DML macro-checked.

- Start historical-schema tests (`src/test.rs`) with an empty public schema;
  CI's test template may already contain all migrations.
- Use SQL fixtures (`src/test/*.sql`) for statements that target a historical
  schema; current-schema SQLx macros cannot validate columns that have since
  been removed or added.
- Exercise concurrent indexes through SQLx's migrator, outside explicit
  transactions.
- Keep the migrations fingerprint `build.rs` passes as a cfg: sccache keys this
  crate on its arguments, and without it CI reused a migrator missing a renamed
  migration.
