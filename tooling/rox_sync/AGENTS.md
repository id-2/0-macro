# Rox upstream sync and daily PR pipeline

Automated 24-hour upstream intake, rebrand-normalized 3-way merge, gate checks,
and GitHub Pull Request creator for `id-2/0-macro`.

## Map

- `daily_sync.py` — Rebrand-normalized 3-way merge (`T(base)`, `main`, `T(upstream)`), gate runner, and PR publisher.
- `sync.py` / `intake.sh` / `gates.py` — Low-level deterministic tree planner and receipt validator.
- `test_daily_sync.py` — End-to-end fixture tests (no-op, clean upstream crate edit, conflict report).

## Checks

- `python3 -m unittest discover -s tooling/rox_sync -p 'test_*.py'`
