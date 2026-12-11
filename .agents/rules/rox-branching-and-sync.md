---
description: "Mandatory Rox branching, PR-only main merges, dated backup/archive preservation, programmatic deep rebrand, and 24-hour upstream sync workflow."
alwaysApply: true
---

# Rox branching, backups, deep rebrand, and 24-hour upstream sync

Full branch map and runbook: [docs/rox-branching.md](../../docs/rox-branching.md)
and [docs/rox-autosync/spec.md](../../docs/rox-autosync/spec.md).

## Branch taxonomy and PR-only `main`

- **`main`** is the single canonical product trunk (rebranded Rox + latest synced
  upstream). Direct pushes, force-pushes, and deletions on `main` are blocked by
  GitHub Ruleset; every change enters `main` via a reviewed Pull Request.
- **`rox/workspace-YYYY-MM-DD`** is the active integration copy cut from a
  verified post-sync `main` snapshot for staging multi-feature waves.
- **Task branches (`feat/<slug>`, `fix/<slug>`, `chore/<slug>`, `docs/<slug>`)**:
  every incoming task starts in its own dedicated branch cut from `main` (or the
  active `rox/workspace-*` branch) inside a linked git worktree, and merges back
  via Pull Request after verification.
- **`upstream/main`** is a read-only fast-forward mirror of official upstream
  `main`. Never commit Rox changes onto `upstream/main` and never push to the
  upstream repository.
- **`backup/rox-*` and `archive/*`** are immutable historical snapshots protected
  by GitHub Ruleset (no deletion, no force-push, no mutation). Never delete old
  or divergent branches; archive them under `archive/<original-name>` and cut a
  dated `backup/rox-synced-YYYY-MM-DD-<shortsha>` branch after major syncs.

## Programmatic deep rebrand and daily 24h sync

- **Never perform manual mass brand search-and-replace.** Always run the
  idempotent rebrand engine `python3 tooling/rox_rebrand/apply.py` and verify
  `python3 tooling/rox_rebrand/apply.py --check` plus
  `bash scripts/check-old-brand.sh` (both must exit `0`).
- **Database compatibility invariant:** Never rename physical PostgreSQL tables,
  columns, enum types, or modify historical applied `.sql` migration files
  (checksums are immutable). Keep `-v2` feature-flag suffix isolation in
  `feature_flags_core` and `apps/web/src/lib/core/constant/featureFlags.ts`.
- **24-hour upstream sync (`sync/upstream-YYYY-MM-DD`):** Runs every 24 hours on
  the external sync controller (`rox-autosync.timer`, `rox-sync-ctl`) using
  rebrand-normalized 3-way merge (`apply.py` projection on `merge-base` and
  `upstream/main`, then `git merge-tree --write-tree`), opening a dedicated sync
  PR against `main` (or a conflict report issue if structural overlap occurs).
