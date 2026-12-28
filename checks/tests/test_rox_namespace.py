"""A stale validator or ambiguous protected name must fail the repository gate."""

import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "checks" / "python"))

import rox_namespace as rule  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from tooling.rox_namespace import migrate  # noqa: E402


class RoxNamespace(unittest.TestCase):
    def test_only_identifiers_fit_for_claims_reach_the_validators(self):
        self.assertEqual(
            rule.claim_names([".well-known", "bad..label", "ok", "release.log"]),
            ["release.log"],
        )
        for invalid in (["aaa", "aaa"], ["zzz", "aaa"], ["Case"], ["not/a/path"]):
            with self.assertRaises(ValueError):
                rule.claim_names(invalid)

    def test_stale_registry_drift(self):
        with tempfile.TemporaryDirectory() as temp, contextlib.chdir(temp):
            rule.REGISTRY.parent.mkdir(parents=True)
            rule.REGISTRY.write_text(json.dumps(["docs", "stats"]))
            self.assertEqual(rule.main(write=True), 0)
            self.assertEqual(rule.main(), 0)
            for path in (rule.RUST, rule.WEB):
                path.write_text(path.read_text().replace("stats", "lost"))
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    self.assertEqual(rule.main(), 1)
                self.assertIn(str(path), out.getvalue())
                self.assertEqual(rule.main(write=True), 0)

    def test_receipt_is_durable_before_commit_and_never_overwritten(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "receipt.json"
            receipt = [{"normalized": "stats"}]
            connection = mock.MagicMock()
            connection.execute.return_value.fetchone.return_value = (receipt,)
            events = []

            def commit(exc_type, *_):
                self.assertIsNone(exc_type)
                self.assertEqual(json.loads(path.read_text()), receipt)
                self.assertEqual(path.stat().st_mode & 0o777, 0o600)
                events.append("commit")

            tx = connection.transaction.return_value
            tx.__exit__.side_effect = commit
            with mock.patch.object(migrate.os, "fsync", side_effect=lambda _: events.append("sync")):
                migrate.apply(connection, path)
            self.assertEqual(events, ["sync", "sync", "commit"])
            tx.__exit__.side_effect = None
            with self.assertRaises(FileExistsError):
                migrate.apply(connection, path)
            self.assertIs(tx.__exit__.call_args.args[0], FileExistsError)
            self.assertEqual(json.loads(path.read_text()), receipt)

    def test_failed_receipt_sync_aborts_before_commit(self):
        for failure in ([OSError("file")], [None, OSError("directory")]):
            with self.subTest(failure=failure), tempfile.TemporaryDirectory() as temp:
                connection = mock.MagicMock()
                connection.execute.return_value.fetchone.return_value = ([],)
                with mock.patch.object(migrate.os, "fsync", side_effect=failure):
                    with self.assertRaises(OSError):
                        migrate.apply(connection, Path(temp) / "receipt.json")
                exit_call = connection.transaction.return_value.__exit__.call_args
                self.assertIs(exit_call.args[0], OSError)
