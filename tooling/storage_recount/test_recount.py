"""Tests of the storage recount.

The database tests need `RECOUNT_TEST_PSQL`, a psql command for a scratch
server with RoxDB's schema in the connected database. Each test copies that
database and drops its copy.
"""

from __future__ import annotations

import contextlib
import io
import json
import os
import shlex
import subprocess
import tempfile
import threading
import unittest
import uuid
from pathlib import Path

import recount

PSQL = os.environ.get("RECOUNT_TEST_PSQL")
OWNER = "macro|owner@example.com"
PERSON = "0e000000-0000-0000-0000-000000000001"
ACCOUNT = "0a000000-0000-0000-0000-000000000001"
PDF, WORD, ODD_WORD, NOTE = (f"0d000000-0000-0000-0000-00000000000{n}" for n in range(1, 5))
PART_A, PART_B = "a" * 64, "b" * 64

SEED = f"""
INSERT INTO rox_user (id, username, email, stripe_customer_id)
VALUES ('{PERSON}', 'owner', 'owner@example.com', 'cus_owner');
INSERT INTO "User" (id, email, rox_user_id) VALUES ('{OWNER}', 'owner@example.com', '{PERSON}');
INSERT INTO accounts (id) VALUES ('{ACCOUNT}');
INSERT INTO account_user_links (account_id, user_profile_id, is_primary)
VALUES ('{ACCOUNT}', '{OWNER}', TRUE);
INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes) VALUES ('account', '{ACCOUNT}', 1000);
UPDATE storage_accounts SET usage_complete = FALSE;
INSERT INTO "Document" (id, name, owner, "fileType", "deletedAt") VALUES
    ('{PDF}', 'pdf', '{OWNER}', 'pdf', NULL), ('{WORD}', 'word', '{OWNER}', 'docx', now()),
    ('{ODD_WORD}', 'odd', '{OWNER}', 'docx', NULL), ('{NOTE}', 'note', '{OWNER}', 'md', NULL);
INSERT INTO "DocumentInstance" (id, "documentId", sha) VALUES
    (1, '{PDF}', 'x'), (2, '{PDF}', 'y'), (3, '{NOTE}', 'z');
INSERT INTO "DocumentBom" (id, "documentId") VALUES (1, '{WORD}'), (2, '{ODD_WORD}'), (3, '{ODD_WORD}');
INSERT INTO "BomPart" (id, sha, path, "documentBomId") VALUES
    ('p1', '{PART_A}', 'a.xml', 1), ('p2', '{PART_B}', 'b.xml', 1), ('p3', '{PART_B}', 'copy.xml', 1);
"""
LISTING = f"""\
{OWNER}/{PDF}/1\t100
{OWNER}/{PDF}/2.pdf\t20
{OWNER}/{WORD}/converted.pdf\t5000
{OWNER}/{ODD_WORD}/original.docx\t7
{PART_A}\t3
{PART_B}\t4
sync_service_snapshot/{NOTE}\t900
"""
# 100 + 20, the two different parts, and the original once.
TOTAL = 134


class ReadListing(unittest.TestCase):
    def test_keeps_ids_and_leaves_out_owners(self) -> None:
        rows, objects, skipped = recount.read_listing(LISTING.splitlines(keepends=True))
        self.assertEqual((objects, skipped), (7, 2))
        self.assertIn(f"version\t{PDF}\t2\t20", rows)
        self.assertNotIn("example.com", "".join(rows))

    def test_refuses_what_is_not_a_listing(self) -> None:
        for text in ("", "None\n", "a/b/1 100\n", "a/b/1\t-5\n"):
            with self.subTest(text), self.assertRaises(recount.Refused):
                recount.read_listing(text.splitlines(keepends=True))


@unittest.skipUnless(PSQL, "RECOUNT_TEST_PSQL is not set")
class AgainstDatabase(unittest.TestCase):
    def setUp(self) -> None:
        self.name = f"recount_{uuid.uuid4().hex[:12]}"
        self.psql = f"{PSQL} -d {self.name}"
        source = self.sql("SELECT current_database()", PSQL)
        self.sql(f'CREATE DATABASE {self.name} TEMPLATE "{source}"', f"{PSQL} -d postgres")
        self.addCleanup(self.sql, f"DROP DATABASE {self.name} WITH (FORCE)", f"{PSQL} -d postgres")
        self.sql(SEED)
        self.folder = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.listing = self.folder / "listing.tsv"
        self.listing.write_text(LISTING)

    def sql(self, text: str, psql: str | None = None) -> str:
        return subprocess.run(
            [*shlex.split(psql or self.psql), "-X", "-q", "-A", "-t", "-v", "ON_ERROR_STOP=1"],
            input=text,
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()

    def account(self) -> str:
        return self.sql("SELECT used_bytes, usage_complete FROM storage_accounts")

    def run_tool(self, *arguments: str) -> tuple[int, list[dict], str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = recount.main(["--psql", self.psql, "--json", *arguments])
        lines = [line for line in out.getvalue().splitlines() if line.startswith("{")]
        return code, [json.loads(line) for line in lines], err.getvalue()

    def execute(self, journal: str = "journal.json", *more: str) -> tuple[int, list[dict], str]:
        return self.run_tool(
            *("--listing", str(self.listing), "--execute", "--yes", "--database", self.name),
            *("--allow-no-object", "1", "--journal", str(self.folder / journal), *more),
        )

    def test_reports_without_writing(self) -> None:
        before = self.sql("SELECT s.*, s.xmin FROM storage_accounts s")
        code, [found], _ = self.run_tool("--listing", str(self.listing))
        self.assertEqual(code, 0)
        self.assertEqual(found["total"]["mode"], "dry_run")
        self.assertEqual(found["total"]["add_bytes"], TOTAL)
        self.assertEqual(found["total"]["word_estimates"], 2)
        # The odd Word file's earlier version. The note needs no object.
        self.assertEqual(found["total"]["no_object"], 1)
        self.assertEqual(self.sql("SELECT s.*, s.xmin FROM storage_accounts s"), before)
        self.assertEqual(self.sql("SELECT count(*) FROM document_storage_usage"), "0")

    def test_counts_once_and_can_be_undone(self) -> None:
        self.assertEqual(self.execute()[0], 0)
        self.assertEqual(self.account(), f"{TOTAL}|t")
        code, _, errors = self.execute("second.json")
        self.assertEqual((code, errors), (0, "Nothing to recount.\n"))
        self.assertEqual(self.account(), f"{TOTAL}|t")

        journal = str(self.folder / "journal.json")
        code, _, _ = self.run_tool("--undo", journal, "--database", self.name, "--yes")
        self.assertEqual((code, self.account()), (0, "0|f"))
        self.assertEqual(self.execute("third.json")[0], 0)
        self.assertEqual(self.account(), f"{TOTAL}|t")

    def test_finds_uploads_the_old_servers_did_not_count(self) -> None:
        self.assertEqual(self.execute()[0], 0)
        self.sql(
            f"""INSERT INTO "DocumentInstance" (id, "documentId", sha) VALUES (9, '{PDF}', 'n');
            INSERT INTO "DocumentBom" (id, "documentId") VALUES (9, '{WORD}');
            INSERT INTO "BomPart" (id, sha, path, "documentBomId") VALUES ('p9', '{PART_A}', 'a.xml', 9);"""
        )
        self.listing.write_text(f"{LISTING}{OWNER}/{PDF}/9\t50\n")
        # The account still says it is exact.
        self.assertEqual(self.account(), f"{TOTAL}|t")
        self.assertEqual(self.execute("again.json")[0], 0)
        self.assertEqual(self.account(), f"{TOTAL + 50 + 3}|t")

    def test_counts_for_an_account_whose_storage_row_comes_later(self) -> None:
        self.sql("DELETE FROM storage_accounts")
        self.assertEqual(self.execute()[0], 0)
        self.sql(
            f"INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes) VALUES ('account', '{ACCOUNT}', 9)"
        )
        self.assertEqual(self.sql("SELECT used_bytes FROM storage_accounts"), str(TOTAL))

    def test_keeps_a_size_the_new_servers_recorded(self) -> None:
        self.sql(f"INSERT INTO document_storage_usage VALUES ('{PDF}', 'instance', 1, '{ACCOUNT}', 60)")
        self.assertEqual(self.execute()[0], 0)
        self.assertEqual(self.account(), f"{TOTAL - 40}|t")
        self.assertEqual(self.sql("SELECT count(*) FROM document_storage_usage"), "4")

    def test_leaves_an_account_whose_total_is_already_wrong(self) -> None:
        self.sql("UPDATE storage_accounts SET used_bytes = 77")
        _, [found], _ = self.run_tool("--listing", str(self.listing))
        self.assertEqual(found["accounts"][0]["state"], "differs")
        self.assertEqual(self.execute()[0], 0)
        self.assertEqual(self.account(), "77|f")

    def test_refuses_the_wrong_bucket_and_the_wrong_database(self) -> None:
        self.listing.write_text("someone/else/1\t5\n")
        code, _, errors = self.execute()
        self.assertEqual(code, 3)
        self.assertIn("have no object", errors)
        self.listing.write_text(LISTING)
        code, _, errors = self.execute("j.json", "--database", "other")
        self.assertEqual((code, self.account()), (3, "0|f"))

    def test_a_failed_account_is_left_whole_for_the_next_run(self) -> None:
        self.sql("ALTER TABLE storage_accounts ADD CONSTRAINT small CHECK (used_bytes < 100)")
        self.assertEqual(self.execute()[0], 1)
        self.assertEqual(self.account(), "0|f")
        self.assertEqual(self.sql("SELECT count(*) FROM document_storage_usage"), "0")
        self.sql("ALTER TABLE storage_accounts DROP CONSTRAINT small")
        self.assertEqual(self.execute("next.json")[0], 0)
        self.assertEqual(self.account(), f"{TOTAL}|t")

    def test_uploads_and_deletions_during_the_run_stay_counted(self) -> None:
        versions = range(1000, 5000)
        self.sql(
            f"""INSERT INTO "DocumentInstance" (id, "documentId", sha)
            SELECT n, '{PDF}', 'n' FROM generate_series({versions.start}, {versions.stop - 1}) n;"""
        )
        extra = "".join(f"{OWNER}/{PDF}/{n}\t10\n" for n in versions)
        self.listing.write_text(LISTING + extra)
        failures: list[Exception] = []
        started = threading.Event()

        def upload(first: int) -> None:
            # What the upload finalizer runs, one version at a time.
            script = "".join(
                f"""INSERT INTO document_storage_usage VALUES ('{PDF}', 'instance', {n}, '{ACCOUNT}', 11)
                ON CONFLICT (document_id, version_kind, version_id) DO UPDATE
                SET size_bytes = EXCLUDED.size_bytes
                WHERE document_storage_usage.size_bytes <> EXCLUDED.size_bytes;\n"""
                for n in versions[first::7]
            )
            started.set()
            try:
                self.sql(script)
            except subprocess.CalledProcessError as error:
                failures.append(error)

        uploads = [threading.Thread(target=upload, args=(first,)) for first in range(3)]
        for thread in uploads:
            thread.start()
        started.wait()
        self.sql(f"""DELETE FROM "Document" WHERE id = '{WORD}'""")
        code, _, errors = self.execute()
        for thread in uploads:
            thread.join()

        self.assertEqual((code, failures), (0, []), errors)
        uploaded = sum(len(versions[first::7]) for first in range(3))
        expected = 100 + 20 + 7 + 10 * len(versions) + uploaded
        self.assertEqual(self.account(), f"{expected}|t")
        self.assertEqual(
            self.sql("SELECT sum(size_bytes) FROM document_storage_usage"), str(expected)
        )


if __name__ == "__main__":
    unittest.main()
