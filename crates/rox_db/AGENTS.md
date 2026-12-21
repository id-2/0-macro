# crates/rox_db

## What it is

RoxDB, the main PostgreSQL database: `rox_db_client` owns its migrations
(`rox_db_client/migrations/`) and the shared compile-time-checked queries,
and `rox_db_migrator` embeds those migrations without pulling in the client.

Layer: `domain` in [`.config/layers.toml`](../../.config/layers.toml), which
lists what this group may depend on. `cargo x deps` reports edges that break it.

## Crates

| Crate | What it is |
| --- | --- |
| [`rox_db_client`](rox_db_client/AGENTS.md) | The database client crate for RoxDB, owning its migrations and most of the compile-time-checked queries used across Rust services. |
| [`rox_db_migrator`](rox_db_migrator/AGENTS.md) | RoxDB's embedded SQLx migrator (`ROX_DB_MIGRATIONS`), without the database client. |

## Gotchas

- The migrations path, `crates/rox_db/rox_db_client/migrations`, is wired
  into CODEOWNERS, `just` recipes, CI actions, Docker, `xtask_local` and every
  `#[sqlx::test(migrations = ...)]`. Moving it means updating all of them.
- Applied migration files never change; see the `sqlx-migration` skill.
