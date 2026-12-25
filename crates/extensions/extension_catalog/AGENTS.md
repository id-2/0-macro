# extension_catalog

## What it is

Extensions: the signed catalog that decides which bundled releases a profile may enable. Index, revocation
list, `release.json`, Ed25519 envelopes, trust roots, and the curator CLI (`cargo x extensions`).

## Start here

- `src/model.rs`: wire types; `extensions/schemas/` is generated from them.
- `src/verify.rs`: client order of checks, history rules, `check_enable` gate for the service.
- `src/signature.rs`: signed message and domain separation.

## Scope

- Owns: canonical JSON, content hash, deterministic archive and its safe inspection, signing and
  verification, publish and revoke transforms, the CLI behind feature `cli`.
- Not here: manifest validation → `crates/extension_manifest`; install state, consent, audit →
  `crates/extensions`.

## Boundaries

- Depends on: no Rox crate. No database, no network.
- Used by: `tooling/xtask/crates/xtask_extensions` (feature `cli`), `crates/extensions` (library only).

## Checks

- `cargo test -p extension_catalog`
- `cargo x extensions check --all` after any change under `extensions/` or a package source.

## Gotchas

- A published `(id, version)` never changes. Only the placeholder hash `sha256:000...0` may be filled once.
- Every document is written through `to_canonical_json`; a hand-edited `release.json` fails `check` with 22.
- A bot template's source is `extensions/catalog/bots/<id>/rox-extension.json`, and only templates live there; every other package's is under `apps/web/src/extensions`, except
  `rox.test-bundle` in `extensions/testdata`, which only `test-catalog` signs, for a local stack.
- No private key in the repository: `sign` refuses key paths inside it. Tests generate keys in domain `test`.
- `TrustAnchor::from_roots_file` refuses a `test` key: test keys exist only inside one build.
- The production key comes from `keygen`; `renew` keeps both documents inside their validity
  (`src/renewal.rs`, `src/cli/renewal.rs`). Runbook: `docs/runbooks/extensions-catalog-signing.md`.
