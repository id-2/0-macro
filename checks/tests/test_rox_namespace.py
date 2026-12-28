"""A stale validator or ambiguous protected name must fail the repository gate."""

import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "checks" / "python"))

import rox_namespace as rule  # noqa: E402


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
