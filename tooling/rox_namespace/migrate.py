"""Render an operator-only PostgreSQL plan or guarded undo, or run a backfill.

Read the adjacent runbook first. Only --apply connects to the database.
"""

import argparse
import json
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "checks/checks/python"))
from rox_namespace import REGISTRY, claim_names  # noqa: E402


def literal(value):
    return "'" + json.dumps(value, separators=(",", ":")).replace("'", "''") + "'::jsonb"


def inventory(names):
    # Exact canonical joins for the registry, plus a conservative check for
    # noncanonical historical rows. Mailbox ownership includes blocked states.
    return f"""
WITH requested AS (
    SELECT jsonb_array_elements_text({literal(names)}) AS normalized
), legacy AS (
    SELECT DISTINCT r.normalized
    FROM requested r
    JOIN public.rox_user u ON lower(btrim(u.username)) = r.normalized
), mail AS (
    SELECT DISTINCT r.normalized
    FROM requested r
    JOIN public.rox_mailboxes m ON lower(btrim(m.handle)) = r.normalized
), aliases AS (
    SELECT DISTINCT r.normalized
    FROM requested r
    JOIN public.handles h ON lower(btrim(h.normalized)) = r.normalized
    WHERE h.normalized <> r.normalized
), decision AS MATERIALIZED (
    SELECT r.normalized, h.reservation_id, h.expires_at, h.updated_at,
           CASE
               WHEN a.normalized IS NOT NULL THEN 'noncanonical_collision'
               WHEN h.state = 'active' THEN 'active_' || h.owner_kind
               WHEN h.state = 'retired' THEN 'retired'
               WHEN l.normalized IS NOT NULL THEN 'legacy_user'
               WHEN m.normalized IS NOT NULL THEN 'mailbox'
               WHEN h.state = 'system_reserved' THEN 'already_protected'
               WHEN h.normalized IS NULL THEN 'available'
               WHEN h.state = 'reserved' AND h.owner_kind = 'reserved'
                    AND h.account_id IS NULL AND h.team_id IS NULL
                    AND h.expires_at <= CURRENT_TIMESTAMP THEN 'expired'
               ELSE 'held_or_inconsistent'
           END AS status
    FROM requested r
    LEFT JOIN public.handles h USING (normalized)
    LEFT JOIN aliases a USING (normalized)
    LEFT JOIN legacy l USING (normalized)
    LEFT JOIN mail m USING (normalized)
)
"""


PLAN = """
SELECT normalized, status FROM decision ORDER BY normalized;
"""

BACKFILL = """
, changed AS (
    INSERT INTO public.handles AS h (normalized, owner_kind, state)
    SELECT normalized, 'reserved', 'system_reserved'
    FROM decision
    WHERE status IN ('available', 'expired')
    ORDER BY normalized
    ON CONFLICT (normalized) DO UPDATE
    SET state = 'system_reserved', reservation_id = NULL, expires_at = NULL,
        updated_at = CURRENT_TIMESTAMP, version = h.version + 1
    WHERE h.state = 'reserved' AND h.owner_kind = 'reserved'
      AND h.account_id IS NULL AND h.team_id IS NULL
      AND h.expires_at <= CURRENT_TIMESTAMP
    RETURNING normalized, xmin::text AS revision, version, created_at, updated_at
)
SELECT COALESCE(jsonb_agg(jsonb_build_object(
    'normalized', c.normalized, 'revision', c.revision, 'version', c.version,
    'created_at', c.created_at, 'updated_at', c.updated_at, 'prior', d.status,
    'prior_id', d.reservation_id, 'prior_expiry', d.expires_at, 'prior_updated', d.updated_at
) ORDER BY c.normalized), '[]'::jsonb) AS receipt
FROM changed c JOIN decision d USING (normalized);
"""


def undo(receipt, names):
    if not isinstance(receipt, list):
        raise ValueError("expected the JSON array from a successful backfill")
    allowed = set(names)
    for entry in receipt:
        if entry["normalized"] not in allowed or entry["prior"] not in ("available", "expired"):
            raise ValueError("receipt differs from this release")
        allowed.remove(entry["normalized"])
    return f"""
WITH receipt AS (
    SELECT * FROM jsonb_to_recordset({literal(receipt)}) AS row_data(
        normalized text, revision text, version bigint, created_at timestamptz,
        updated_at timestamptz, prior text, prior_id uuid, prior_expiry timestamptz,
        prior_updated timestamptz
    )
), eligible AS MATERIALIZED (
    SELECT r.*
    FROM receipt r JOIN public.handles h USING (normalized)
    WHERE h.xmin::text = r.revision AND h.version = r.version
      AND h.created_at = r.created_at AND h.updated_at = r.updated_at
      AND h.state = 'system_reserved' AND h.owner_kind = 'reserved'
      AND h.account_id IS NULL AND h.team_id IS NULL
      AND h.reservation_id IS NULL AND h.expires_at IS NULL
), removed AS (
    DELETE FROM public.handles h USING eligible e
    WHERE h.normalized = e.normalized AND e.prior = 'available'
    RETURNING h.normalized
), restored AS (
    UPDATE public.handles h
    SET state = 'reserved', reservation_id = e.prior_id, expires_at = e.prior_expiry,
        updated_at = CURRENT_TIMESTAMP, version = h.version + 1
    FROM eligible e
    WHERE h.normalized = e.normalized AND e.prior = 'expired'
      AND e.prior_expiry <= CURRENT_TIMESTAMP
    RETURNING h.normalized
)
SELECT r.normalized,
       CASE WHEN d.normalized IS NOT NULL THEN 'removed'
            WHEN u.normalized IS NOT NULL THEN 'restored_expired'
            ELSE 'skipped_changed_or_absent' END AS status
FROM receipt r LEFT JOIN removed d USING (normalized) LEFT JOIN restored u USING (normalized)
ORDER BY r.normalized;
"""


SETTINGS = """SET LOCAL search_path = pg_catalog;
SET LOCAL standard_conforming_strings = on;
SET LOCAL lock_timeout = '500ms';
SET LOCAL statement_timeout = '2s';
SET LOCAL idle_in_transaction_session_timeout = '5s';
"""

# Exclude concurrent writes on all three ownership paths. Skip a busy database.
LOCKS = """LOCK TABLE public.handles, public.rox_user, public.rox_mailboxes
    IN SHARE ROW EXCLUSIVE MODE NOWAIT;
"""


def registry():
    return claim_names(json.loads((ROOT / REGISTRY).read_text()))


def render(receipt=None):
    names = registry()
    if receipt is not None:
        return "BEGIN;\n" + SETTINGS + LOCKS + undo(receipt, names) + "COMMIT;\n"
    return "BEGIN READ ONLY;\n" + SETTINGS + inventory(names) + PLAN + "COMMIT;\n"


def persist_receipt(path, receipt):
    # Never truncate an earlier run, including one with an unknown commit outcome.
    fd = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as stream:
        json.dump(receipt, stream, separators=(",", ":"))
        stream.write("\n")
        stream.flush()
        os.fsync(stream.fileno())
    directory = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(directory)
    finally:
        os.close(directory)


def apply(connection, path):
    statement = inventory(registry()) + BACKFILL
    with connection.transaction():
        connection.execute(SETTINGS + LOCKS)
        receipt, = connection.execute(statement).fetchone()
        # A failed write, flush or directory sync aborts the transaction.
        persist_receipt(path, receipt)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--apply", type=Path, metavar="NEW_RECEIPT")
    mode.add_argument("--rollback", type=Path, metavar="RECEIPT")
    args = parser.parse_args()
    if args.apply:
        if not os.environ.get("PGSERVICE") and not (
            os.environ.get("PGHOST") and os.environ.get("PGDATABASE")
        ):
            parser.error("set PGSERVICE or both PGHOST and PGDATABASE for --apply")
        import psycopg

        with psycopg.connect("", autocommit=True) as conn:
            apply(conn, args.apply)
    else:
        prior = json.loads(args.rollback.read_text()) if args.rollback else None
        if args.rollback and prior is None:
            parser.error("empty rollback receipt")
        print(render(prior))
