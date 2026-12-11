# Rox programmatic rebrand and patch engine

Deterministic, idempotent codemod and patch runner that transforms upstream
`macro-inc/macro` trees into deep-rebranded Rox trees and enforces brand gates.

## Map

- `rules.py` — crate, package, path, identifier, and allowlist rules.
- `apply.py` — CLI (`--apply`, `--check`, `--reset-pure-rebrand`, `--sqlx-only`).
- `test_rebrand.py` — unit tests for idempotency, SQLx hash updates, and guards.

## Checks

- `python3 -m unittest discover -s tooling/rox_rebrand -p 'test_*.py'`
- `python3 tooling/rox_rebrand/apply.py --check`
- `bash scripts/check-old-brand.sh`
