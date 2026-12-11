# `extension_packages`

Built-in server-side modules for Rox's 50 curated extensions (47 server-backed modules plus 3 shared infrastructure helpers: `executor_adapters`, `mcp_contract_server`, `provider_cli`; 3 packages are web-only: `rox.team-tasks`, `rox.theme-check`, `rox.chat-styling`).

## Boundaries

- `crates/extensions` MUST NOT depend on `crates/extension_packages`; services pass the generated `SERVER_ENTRIES` dispatch table (`src/entries.generated.rs`) into the domain at composition time.
- Package modules MUST NOT import each other directly; cross-package coordination goes through host capabilities, events, and projections.
- No package module receives raw user secrets: external credentials flow exclusively through opaque `secrets.use` references (`SecretRef`) resolved inside trusted host adapters.
- Every package ships two versions (`0.1.0` in `previous/` and `0.1.1` current) for update/rollback verification and carries its attribution/license `NOTICE` under `extensions/<id>/NOTICE`.

## Verification

```sh
cargo test -p extension_packages --all-features
cargo clippy --no-deps -p extension_packages --all-targets --all-features -- -D warnings
```
