"""Run with ROX_NAMESPACE_PG_BIN pointing to a PostgreSQL bin directory for SQL coverage."""

import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
MIGRATIONS = ROOT / "crates/rox_db/rox_db_client/migrations"
SPEC = importlib.util.spec_from_file_location(
    "rox_namespace_migration", ROOT / "tooling/rox_namespace/migrate.py"
)
migration = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(migration)


class NamespaceMigration(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name).resolve()
        self.overlay = self.folder / "labels.json"
        self.overlay.write_text(json.dumps(["fixture-private", "stats", "fixture-private"]))

    def test_overlay_is_additive_idempotent_and_local_to_the_invocation(self):
        before = migration.render()
        plan = migration.render(overlay=self.overlay)
        self.assertNotIn('"fixture-private"', before)
        self.assertEqual(plan.count('"fixture-private"'), 1)
        self.assertEqual(plan.count('"stats"'), 1)
        self.assertEqual(migration.render(), before)
        self.assertTrue(plan.startswith("BEGIN READ ONLY;"))
        self.overlay.write_text('["stats", "fixture-private"]')
        self.assertEqual(migration.render(overlay=self.overlay), plan)

    def test_rejects_malformed_overlay_and_unrelated_rollback(self):
        for invalid in [None, {"label": "foo"}, [1], ["a/b"], ["MixedCase"]]:
            self.overlay.write_text(json.dumps(invalid))
            with self.assertRaises(ValueError):
                migration.registry(self.overlay)
        row = {"normalized": "fixture-private", "prior": "available", "batch": "a" * 64}
        with self.assertRaises(ValueError):
            migration.render(receipt=[row])
        with self.assertRaises(ValueError):
            migration.render(receipt=[dict(row, normalized="stats")] * 2)

    def test_rejects_unmarked_and_mixed_receipts(self):
        row = {"normalized": "stats", "prior": "available"}
        with self.assertRaisesRegex(ValueError, "^receipt_mismatch:"):
            migration.render(receipt=[row])
        with self.assertRaisesRegex(ValueError, "^receipt_mismatch:"):
            migration.render(receipt=[
                dict(row, batch="a" * 64),
                dict(row, normalized="drive", batch="b" * 64),
            ])

    def test_cli_rejects_invalid_receipts_without_printing_contents_or_sql(self):
        path = self.folder / "bad.json"
        for raw in ('["fixture-private"', 'null', '[{"normalized":"fixture-private"}]'):
            with self.subTest(raw=raw):
                path.write_text(raw)
                result = subprocess.run(
                    [sys.executable, "-B", ROOT / "tooling/rox_namespace/migrate.py",
                     "--rollback", path],
                    capture_output=True, text=True, timeout=10,
                )
                self.assertEqual(result.returncode, 2)
                self.assertFalse(result.stdout)
                self.assertIn("receipt_mismatch:", result.stderr)
                self.assertNotIn("fixture-private", result.stderr)

    @unittest.skipUnless(os.getenv("ROX_NAMESPACE_PG_BIN"), "optional isolated PostgreSQL")
    def test_backfill_and_undo_recheck_legacy_owners(self):
        # Only a new temporary cluster. Ignore ambient connection settings.
        pg = Path(os.environ["ROX_NAMESPACE_PG_BIN"]).resolve()
        data = self.folder / "db"
        env = {k: v for k, v in os.environ.items() if not k.startswith("PG")}

        def run(name, *args, sql=None):
            return subprocess.run(
                [pg / name, *args], input=sql, text=True, env=env, check=True,
                stdout=subprocess.PIPE, timeout=45,
            ).stdout.strip()

        run("initdb", "-D", data, "-U", "tester", "--locale=C", "-E", "UTF8",
            "--auth-host=reject", "--auth-local=trust")
        run("pg_ctl", "-D", data, "-l", self.folder / "pg.log", "-w", "start",
            "-o", "-c listen_addresses='' -c unix_socket_directories=. -c shared_buffers=8MB")
        self.addCleanup(run, "pg_ctl", "-D", data, "-w", "-m", "fast", "stop")

        def execute(sql, database="postgres"):
            return run("psql", "-XqAt", "-v", "ON_ERROR_STOP=1", "-h", data,
                       "-U", "tester", "-d", database, sql=sql)

        def rollback_sql(path, policy):
            return subprocess.run(
                [sys.executable, "-B", ROOT / "tooling/rox_namespace/migrate.py",
                 "--rollback", path, "--overlay", policy],
                env=env, capture_output=True, text=True, timeout=45, check=True,
            ).stdout

        def assert_mismatch(sql, database="postgres"):
            result = subprocess.run(
                [pg / "psql", "-XqAt", "-v", "ON_ERROR_STOP=on", "-v", "VERBOSITY=verbose",
                 "-h", data, "-U", "tester", "-d", database],
                input=sql, text=True, capture_output=True, timeout=45, env=env,
            )
            self.assertEqual(result.returncode, 3)
            self.assertFalse(result.stdout)
            self.assertIn("RX001", result.stderr)
            self.assertIn("receipt_mismatch", result.stderr)
            for private_value in ("fixture-private", "prior_id", receipt[0]["batch"],
                                  expired.split("|")[1]):
                self.assertNotIn(private_value, result.stderr)
            self.assertTrue(execute(snapshot, database) == current)

        self.assertEqual(execute("SHOW data_directory;"), str(data))
        ddl = (MIGRATIONS / "20261211000200_rox_webauthn_and_handles.sql").read_text()
        execute("CREATE TABLE accounts(id uuid PRIMARY KEY);"
                "CREATE TABLE rox_user(username text); CREATE TABLE rox_mailboxes(handle text);"
                + ddl[ddl.index("CREATE TABLE IF NOT EXISTS handles"):])
        execute("""
            INSERT INTO accounts VALUES (gen_random_uuid());
            INSERT INTO handles(normalized, owner_kind, state, account_id)
                SELECT 'stats', 'account', 'active', id FROM accounts;
            INSERT INTO handles(normalized, owner_kind, state, expires_at, reservation_id)
                VALUES ('chat', 'reserved', 'reserved', now() + interval '1 hour', gen_random_uuid()),
                       ('drive', 'reserved', 'reserved', now() - interval '1 hour', gen_random_uuid());
        """)
        existing = (
            "SELECT row_to_json(h) FROM handles h "
            "WHERE normalized IN ('stats','chat') ORDER BY normalized;"
        )
        before = execute(existing)
        prior = "SELECT state, reservation_id, expires_at FROM handles WHERE normalized = 'drive';"
        expired = execute(prior)
        def apply(path, *, success=True):
            result = subprocess.run(
                [sys.executable, "-B", ROOT / "tooling/rox_namespace/migrate.py",
                 "--apply", path, "--overlay", self.overlay],
                env={**env, "PGHOST": str(data), "PGDATABASE": "postgres", "PGUSER": "tester"},
                capture_output=True, text=True, timeout=45,
            )
            if success:
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(path.stat().st_mode & 0o777, 0o600)
                return json.loads(path.read_text())
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("FileExistsError", result.stderr)

        snapshot = "SELECT row_to_json(h) FROM handles h ORDER BY normalized;"
        initial = execute(snapshot)
        occupied = self.folder / "existing.json"
        occupied.write_text("keep")
        apply(occupied, success=False)
        self.assertEqual(occupied.read_text(), "keep")
        self.assertTrue(execute(snapshot) == initial)
        receipt = apply(self.folder / "first.json")
        changed = {entry["normalized"] for entry in receipt}
        self.assertIn("fixture-private", changed)
        self.assertFalse({"stats", "chat"} & changed)
        self.assertEqual(apply(self.folder / "repeat.json"), [])
        current = execute(snapshot)
        self.assertEqual(execute(rollback_sql(self.folder / "repeat.json", self.overlay)), "")
        self.assertTrue(execute(snapshot) == current)
        undo = rollback_sql(self.folder / "first.json", self.overlay)
        # An identical copy can also share xmin, timestamps and row versions.
        execute("CREATE DATABASE other_target TEMPLATE postgres;", "template1")
        with self.subTest(reason="different database"):
            assert_mismatch(undo, "other_target")
        altered = [
            dict(row, prior="available") if row["normalized"] == "drive" else row
            for row in receipt
        ]
        extra = self.folder / "extended.json"
        extra.write_text(json.dumps(["fixture-private", "fixture-additional"]))
        for payload, policy, reason in (
            (altered, self.overlay, "wrong prior"),
            ([dict(receipt[0], prior_id="fixture-private"), *receipt[1:]],
             self.overlay, "malformed prior ID"),
            (receipt[:-1], self.overlay, "incomplete batch"),
            (receipt, extra, "different policy"),
        ):
            with self.subTest(reason=reason):
                bad_receipt = self.folder / "mismatch.json"
                bad_receipt.write_text(json.dumps(payload))
                assert_mismatch(rollback_sql(bad_receipt, policy))
        execute("""
            INSERT INTO rox_user VALUES ('\u2009MAIL\t');
            INSERT INTO rox_mailboxes VALUES ('\u3000Pricing ');
            INSERT INTO handles(normalized, owner_kind, state) VALUES ('LOGIN ', 'reserved', 'retired');
            UPDATE handles SET version = version + 1 WHERE normalized = 'app';
            UPDATE handles SET state = 'active', owner_kind = 'team', team_id = gen_random_uuid()
                WHERE normalized = 'status';
        """)
        owner = "SELECT row_to_json(h) FROM handles h WHERE normalized = 'status';"
        new_owner = execute(owner)
        self.assertTrue(new_owner)
        result = dict(line.split("|") for line in execute(undo).splitlines())
        for label in ("mail", "pricing", "login", "app", "status"):
            self.assertEqual(result[label], "skipped_changed_or_absent")
        self.assertEqual(execute(owner), new_owner)
        self.assertEqual(result["drive"], "restored_expired")
        self.assertEqual(execute(prior), expired)
        self.assertEqual(result["fixture-private"], "removed")
        self.assertEqual(execute(existing), before)
        second = dict(line.split("|") for line in execute(undo).splitlines())
        self.assertEqual(second, dict.fromkeys(changed, "skipped_changed_or_absent"))
