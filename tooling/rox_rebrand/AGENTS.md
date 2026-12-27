# Rox programmatic rebrand and patch engine

Deterministic, idempotent codemod and patch runner that transforms upstream
`macro-inc/macro` trees into deep-rebranded Rox trees and enforces brand gates.

## Map

- `rules.py` — crate, package, path, identifier, and allowlist rules.
- `apply.py` — CLI (`--apply`, `--check`, `--reset-pure-rebrand`, `--sqlx-only`).
- `visible_name.py` — the bare name in text people read, and where it is data;
  as a script it lists leftovers (`check-old-brand.sh` runs it). In `crates/`,
  `services/` and the agent packages only string literals and prompt files change;
  comments, the SDK class `Macro`, SQL and names looked up later stay.
- `test_rebrand.py` — unit tests for idempotency, SQLx hash updates, and guards.

## Boundaries

- `Cargo.lock` rewrites only local package identities and their dependency edges;
  registry/git package names, source URLs, versions and checksums stay unchanged.
- Preserve authored postmortems. Purge an upstream record only when its primary
  PR link before the first section identifies `macro-inc/macro` and agrees with
  the frontmatter PR number. Prior-art citations and year directories do not
  establish provenance; keep ambiguous files for the normal privacy checks.

## Checks

- `python3 -m unittest discover -s tooling/rox_rebrand -p 'test_*.py'`
- `python3 tooling/rox_rebrand/apply.py --check`
- `bash scripts/check-old-brand.sh`
