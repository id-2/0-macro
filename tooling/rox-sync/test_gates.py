"""Run with python3 -m unittest discover -s tooling/rox-sync -p test_gates.py."""

from contextlib import redirect_stdout
import hashlib
from io import StringIO
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

import gates


class GatesTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        scratch = tempfile.TemporaryDirectory()
        cls.addClassCleanup(scratch.cleanup)
        cls.root = Path(scratch.name)
        cls.repo = cls.root / "objects"
        cls.repo.mkdir()
        cls.git("init", "--quiet", "--object-format=sha1")
        cls.git("remote", "add", "origin", "https://github.com/id-2/0-macro.git")
        cls.base_tree = cls.git("mktree", text="")
        base = cls.git("commit-tree", cls.base_tree, "-m", "current ROX source")
        upstream = cls.git("commit-tree", cls.base_tree, "-m", "official upstream pin")

        for definition in gates.CHECKS.values():
            for path in definition["paths"]:
                file = cls.repo / path
                file.parent.mkdir(exist_ok=True, parents=True)
                file.write_text("fixture, never executed\n", encoding="utf-8")
        cls.git("add", ".")
        tree = cls.git("write-tree")
        candidate = cls.git("commit-tree", tree, "-p", base, "-p", upstream, "-m", "reviewed candidate")
        cls.candidate_without_upstream = cls.git("commit-tree", tree, "-p", base, "-m", "upstream not merged")
        cls.pins = {
            "candidate": candidate,
            "tree": tree,
            "base": base,
            "upstream": upstream,
            "artifact": hashlib.sha256(b"selected OCI manifest").hexdigest(),
        }

        cls.required_path = "docs/old-brand-allowlist.md"
        blob = cls.git("hash-object", "-w", "--stdin", text="elsewhere")
        cls.git("update-index", "--cacheinfo", f"120000,{blob},{cls.required_path}")
        cls.symlink_tree = cls.git("write-tree")
        cls.symlink_candidate = cls.git(
            "commit-tree", cls.symlink_tree, "-p", base, "-p", upstream, "-m", "symlinked allowlist"
        )

    @classmethod
    def git(cls, *args, text=None, repo=None):
        return subprocess.run(
            ["git", "-C", str(repo or cls.repo), *args],
            input=text,
            env={
                "PATH": os.defpath,
                "GIT_CONFIG_NOSYSTEM": "1",
                "GIT_CONFIG_GLOBAL": os.devnull,
                "GIT_AUTHOR_NAME": "Fixture",
                "GIT_AUTHOR_EMAIL": "fixture@example.test",
                "GIT_AUTHOR_DATE": "2000-01-01T00:00:00Z",
                "GIT_COMMITTER_NAME": "Fixture",
                "GIT_COMMITTER_EMAIL": "fixture@example.test",
                "GIT_COMMITTER_DATE": "2000-01-01T00:00:00Z",
            },
            check=True,
            text=True,
            capture_output=True,
            timeout=5,
        ).stdout.strip()

    @staticmethod
    def russian_status(**changes):
        return {"language": "ru", "missing": [], "stale": [], "placeholderMismatch": [], **changes}

    def receipt(self, pins=None):
        pins = pins or self.pins
        checks = {}
        for name, definition in gates.CHECKS.items():
            result = {
                "status": "passed",
                "exit_code": 0,
                "evidence_sha256": hashlib.sha256(f"synthetic evidence: {name}".encode()).hexdigest(),
            }
            if "tests_run" in definition["result_fields"]:
                result.update(tests_run=1, tests_skipped=0, tests_failed=0)
            if "suites" in definition:
                result["suites"] = {
                    suite: {"tests_run": 1, "tests_skipped": 0, "tests_failed": 0}
                    for suite in definition["suites"]
                }
            checks[name] = result
        checks["i18n_ru"]["i18n_status"] = [self.russian_status()]
        checks["image_build"]["artifact"] = pins["artifact"]
        return {
            "schema": 1,
            "policy_sha256": gates.POLICY_DIGEST,
            "repository": "id-2/0-macro",
            **pins,
            "checks": checks,
        }

    def run_action(self, *args):
        with redirect_stdout(StringIO()) as output:
            code = gates.main(args)
        return code, json.loads(output.getvalue())

    def run_validate(self, receipt=None, *, pins=None, digest=None, omit_digest=False, repo=None):
        pins = pins or self.pins
        receipt = self.receipt(pins) if receipt is None else receipt
        raw = receipt if isinstance(receipt, bytes) else json.dumps(receipt).encode()
        path = self.root / self._testMethodName
        path.write_bytes(raw)
        args = ["validate", "--repo", str(repo or self.repo), "--receipt", str(path)]
        args.extend(part for name, value in pins.items() for part in (f"--{name}", value))
        if not omit_digest:
            # Simulate the independent digest a trusted producer already supplied.
            args.extend(("--receipt-sha256", digest or hashlib.sha256(raw).hexdigest()))
        return self.run_action(*args)

    def assert_blocked(self, outcome, gate, reason):
        code, result = outcome
        self.assertEqual(code, 2)
        self.assertEqual(result["status"], "blocked")
        self.assertFalse(result["eligible"])
        self.assertIn((gate, reason), [(item["gate"], item["reason"]) for item in result["blockers"]])

    def test_exact_trusted_candidate_is_eligible(self):
        code, result = self.run_validate()
        self.assertEqual(code, 0)
        self.assertTrue(result["eligible"])
        self.assertEqual(result["pins"], self.pins)

    def test_without_independently_authenticated_digest_is_blocked(self):
        self.assert_blocked(self.run_validate(omit_digest=True), "receipt", "missing_or_invalid_trusted_sha256")

    def test_altered_receipt_is_blocked_even_if_still_valid_json(self):
        receipt = json.dumps(self.receipt()).encode()
        before = hashlib.sha256(receipt).hexdigest()
        self.assert_blocked(self.run_validate(receipt + b"\n", digest=before), "receipt", "trusted_sha256_mismatch")

    def test_duplicate_json_keys_are_blocked(self):
        raw = json.dumps(self.receipt()).replace('"schema": 1', '"schema": 2, "schema": 1', 1).encode()
        self.assert_blocked(self.run_validate(raw), "receipt", "invalid_json")

    def test_receipt_for_another_gate_policy_is_blocked(self):
        receipt = {**self.receipt(), "policy_sha256": "0" * 64}
        self.assert_blocked(self.run_validate(receipt), "receipt", "policy_mismatch")

    def test_missing_red_and_skipped_checks_block_release(self):
        receipt = self.receipt()
        del receipt["checks"]["browser_acceptance"]
        receipt["checks"]["brand"].update(status="failed", exit_code=1)
        receipt["checks"]["rollback_rehearsal"].update(status="skipped")
        receipt["checks"]["self_host_auth"].update(tests_run=0)
        suite = "src/lib/i18n/i18n.test.ts"
        receipt["checks"]["app_tests"]["suites"][suite].update(tests_skipped=1)
        outcome = self.run_validate(receipt)
        self.assert_blocked(outcome, "browser_acceptance", "missing")
        self.assert_blocked(outcome, "brand", "not_passed")
        self.assert_blocked(outcome, "rollback_rehearsal", "not_passed")
        self.assert_blocked(outcome, "self_host_auth", "tests_missing_skipped_or_failed")
        self.assert_blocked(outcome, "app_tests", "tests_missing_skipped_or_failed")
        self.assertIn(
            {"gate": "app_tests", "reason": "tests_missing_skipped_or_failed", "suite": suite}, outcome[1]["blockers"]
        )

    def test_app_tests_require_a_nonempty_passing_result_for_every_suite(self):
        suite = "src/features/settings/email-rox-mailbox.test.tsx"
        receipt = self.receipt()
        suites = receipt["checks"]["app_tests"]["suites"]
        del suites[suite]
        outcome = self.run_validate(receipt)
        self.assert_blocked(outcome, "app_tests", "missing_suite")
        self.assertIn({"gate": "app_tests", "reason": "missing_suite", "suite": suite}, outcome[1]["blockers"])
        suites[suite] = {"tests_run": 0, "tests_skipped": 0, "tests_failed": 0}
        self.assert_blocked(self.run_validate(receipt), "app_tests", "tests_missing_skipped_or_failed")

    def test_check_and_validate_block_russian_gaps_even_when_exit_zero(self):
        receipt = self.receipt()
        report_path = self.root / "locale-report.json"
        for field in ("missing", "stale", "placeholderMismatch"):
            with self.subTest(field=field):
                report = [self.russian_status(**{field: [{"key": "common.newLabel", "english": "New label"}]})]
                report_path.write_text(json.dumps(report), encoding="utf-8")
                self.assert_blocked(self.run_action("check", "--i18n-status", str(report_path)), "i18n_ru", field)
                receipt["checks"]["i18n_ru"]["i18n_status"] = report
                self.assert_blocked(self.run_validate(receipt), "i18n_ru", field)

    def test_report_missing_russian_row_is_not_a_clean_report(self):
        report_path = self.root / "missing-russian.json"
        report_path.write_text('[{"language":"de","missing":[],"stale":[],"placeholderMismatch":[]}]', encoding="utf-8")
        self.assert_blocked(
            self.run_action("check", "--i18n-status", str(report_path)), "i18n_ru", "missing_or_invalid_russian_row"
        )

    def test_old_base_receipt_and_candidate_both_block(self):
        current = {**self.pins, "base": self.pins["upstream"]}
        self.assert_blocked(self.run_validate(self.receipt(), pins=current), "base", "receipt_mismatch")
        self.assert_blocked(self.run_validate(pins=current), "base", "candidate_not_based_on_expected_rox")

    def test_only_exact_candidate_tree_and_upstream_are_allowed(self):
        wrong_tree = {**self.pins, "tree": self.base_tree}
        self.assert_blocked(self.run_validate(pins=wrong_tree), "tree", "candidate_tree_mismatch")
        new_upstream = {**self.pins, "upstream": self.pins["base"]}
        self.assert_blocked(self.run_validate(self.receipt(), pins=new_upstream), "upstream", "receipt_mismatch")
        missing_upstream = {**self.pins, "upstream": "0" * 40}
        self.assert_blocked(self.run_validate(pins=missing_upstream), "upstream", "not_an_available_commit")

    def test_available_upstream_must_be_in_the_reviewed_candidate_history(self):
        pins = {**self.pins, "candidate": self.candidate_without_upstream}
        self.assert_blocked(self.run_validate(pins=pins), "upstream", "not_ancestor_of_candidate")

    def test_receipt_and_image_build_must_match_selected_artifact(self):
        selected = {**self.pins, "artifact": hashlib.sha256(b"another OCI image").hexdigest()}
        self.assert_blocked(self.run_validate(self.receipt(), pins=selected), "artifact", "receipt_mismatch")
        receipt = self.receipt(selected)
        receipt["checks"]["image_build"]["artifact"] = self.pins["artifact"]
        self.assert_blocked(self.run_validate(receipt, pins=selected), "image_build", "artifact_mismatch")

    def test_foreign_repository_or_receipt_is_blocked(self):
        foreign = self.root / "foreign-repository"
        foreign.mkdir()
        self.git("init", "--quiet", repo=foreign)
        self.git("remote", "add", "origin", "https://github.com/example/foreign.git", repo=foreign)
        self.assert_blocked(self.run_validate(repo=foreign), "repository", "unexpected_origin")
        receipt = {**self.receipt(), "repository": "example/foreign"}
        self.assert_blocked(self.run_validate(receipt), "repository", "receipt_repository_mismatch")

    def test_attested_check_is_blocked_when_candidate_lacks_regular_input(self):
        pins = {**self.pins, "candidate": self.symlink_candidate, "tree": self.symlink_tree}
        self.assert_blocked(self.run_validate(pins=pins), "brand", "missing_regular_candidate_path")


if __name__ == "__main__":
    unittest.main()
