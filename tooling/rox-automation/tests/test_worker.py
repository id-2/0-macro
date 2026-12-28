"""Tests for path validation, guardrails, run-agent-worker.sh, and the review and release sequence."""

from __future__ import annotations

import hashlib
import hmac
import io
import json
import os
import shlex
import stat
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from contextlib import redirect_stdout
from dataclasses import replace
from pathlib import Path
from unittest.mock import Mock, patch

TESTS_DIR = str(Path(__file__).resolve().parent)
if TESTS_DIR not in sys.path:
    sys.path.insert(0, TESTS_DIR)

from rox_automation.config import Config
from rox_automation.github_client import GitHubClient, GitHubIssue
from rox_automation.linear_client import LinearClient
from rox_automation.review_gate import PRIVACY_CHECK_NAME, evaluate, main as review_gate_main
from rox_automation.review_queue import main as review_queue_main, release_slot, run_release_command
from rox_automation.server import Orchestrator
from rox_automation.state import AutomationStore
from rox_automation.worker import (
    REPO_BRAND_CHECK_CMD,
    REPO_PII_CHECK_CMD,
    WorktreeWorker,
    _validate_workspace_patch_paths,
)
from test_rox_automation import FakeGitHub, FakeLinearGraphQL, FakeSlack, claim_fixture_task


SCRIPT_PATH = Path(__file__).resolve().parents[1] / "scripts" / "run-agent-worker.sh"


def _init_origin_and_repo(root: Path) -> tuple[Path, Path, Path]:
    origin = root / "origin.git"
    repo = root / "repo"
    wt_base = root / "worktrees"
    subprocess.run(["git", "init", "--bare", str(origin)], check=True, capture_output=True)
    subprocess.run(["git", "clone", str(origin), str(repo)], check=True, capture_output=True)
    subprocess.run(["git", "-C", str(repo), "checkout", "-b", "main"], check=True, capture_output=True)
    (repo / "README.md").write_text("root readme\n", encoding="utf-8")
    (repo / "Cargo.toml").write_text("[workspace]\n", encoding="utf-8")
    subprocess.run(["git", "-C", str(repo), "add", "README.md", "Cargo.toml"], check=True, capture_output=True)
    subprocess.run(
        [
            "git",
            "-C",
            str(repo),
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-m",
            "init",
        ],
        check=True,
        capture_output=True,
    )
    subprocess.run(["git", "-C", str(repo), "push", "-u", "origin", "main"], check=True, capture_output=True)
    return origin, repo, wt_base


class WorkspacePatchPathGuardTests(unittest.TestCase):
    def test_earlier_outgoing_commit_cannot_hide_private_marker_from_final_scan(self) -> None:
        for private_field in ("message", "patch"):
            with self.subTest(private_field=private_field), tempfile.TemporaryDirectory() as tmp:
                origin, repo, wt_base = _init_origin_and_repo(Path(tmp))
                github, linear = FakeGitHub(), FakeLinearGraphQL()
                client = LinearClient("synthetic", transport=linear)
                issue = client.create_issue(team_uuid=linear.team_uuid, title="Fixture", description="", label_ids=["lbl-ready"])
                store = AutomationStore(":memory:")
                self.addCleanup(store.close)
                task = claim_fixture_task(store, store.upsert_task(canonical_key=private_field, source="linear", linear_issue_id=issue.id))
                marker = "synthetic-confidential-marker"
                worker = WorktreeWorker(
                    config=Config(repo_dir=str(repo), worktree_base_dir=str(wt_base), worker_cmd="fixture",
                                  extra_privacy_patterns=(marker,)),
                    store=store, linear=client, github=GitHubClient("id-2/0-macro", "synthetic", transport=github),
                    slack=FakeSlack(),
                )

                def make_local_commits(worktree, *_):
                    file = worktree / "README.md"
                    file.write_text(marker if private_field == "patch" else "First clean edit\n")
                    subprocess.run(["git", "add", "README.md"], cwd=worktree, check=True, capture_output=True)
                    subprocess.run(
                        ["git", "-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid",
                         "commit", "-m", marker if private_field == "message" else "First fixture commit"],
                        cwd=worktree, check=True, capture_output=True,
                    )
                    file.write_text("Final clean edit\n")
                    return True, "Local fixture", []

                with patch.object(worker, "_run_external_worker", side_effect=make_local_commits):
                    result = worker.execute_task(task, title=issue.title, spec_md="", linear_issue=issue)
                refs = subprocess.check_output(["git", "-C", str(origin), "for-each-ref", "--format=%(refname)", "refs/heads"], text=True)
                self.assertEqual(refs.splitlines(), ["refs/heads/main"])
                self.assertEqual((result.status, result.pr_number), ("needs_human", None))
                self.assertFalse(github.prs or github.comments)

    def test_validate_workspace_patch_paths_rejects_stubs_and_traversal_and_allows_valid_paths(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            _, repo, _ = _init_origin_and_repo(Path(td))

            for bad_path in (
                "src/rox/stub.py",
                "src/rox/api.py",
                "lib/new_module.py",
                "untracked_root.py",
                "../outside.py",
                "crates/../../outside.py",
                "/etc/passwd",
                ".git/config",
                "crates/.git/config",
                "crates\\..\\outside.py",
                "crates/",
                "",
            ):
                with self.subTest(bad_path=bad_path):
                    ok, reason = _validate_workspace_patch_paths(repo, [bad_path])
                    self.assertFalse(ok, f"Expected {bad_path!r} to be rejected")
                    self.assertTrue(reason)

            # Even if an untracked root file already exists on disk (or is staged after HEAD), it must be rejected.
            (repo / "hallucinated_root.py").write_text("x = 1\n", encoding="utf-8")
            subprocess.run(["git", "-C", str(repo), "add", "hallucinated_root.py"], check=True, capture_output=True)
            ok_untracked, _ = _validate_workspace_patch_paths(repo, ["hallucinated_root.py"])
            self.assertFalse(ok_untracked)

            valid_paths = [
                "crates/documents/kb/src/lib.rs",
                "services/auth/src/main.rs",
                "apps/web/src/index.ts",
                "packages/sdk/src/client.ts",
                "tooling/rox-automation/rox_automation/worker.py",
                "infra/stacks/app/index.ts",
                "checks/checks/python/sample.py",
                "rules/ast-grep/rule.yml",
                "docs/guides/example.md",
                "scripts/helper.sh",
                "postmortems/2026/2026-12-20-pr105-example.md",
                "extensions/sample/manifest.json",
                ".agents/rules/example.md",
                ".github/workflows/ci.yml",
                "README.md",
                "Cargo.toml",
            ]
            ok_valid, reason_valid = _validate_workspace_patch_paths(repo, valid_paths)
            self.assertTrue(ok_valid, reason_valid)

    def test_execute_task_escalates_needs_human_without_pr_when_llm_worker_returns_stub_tree(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            _, repo, wt_base = _init_origin_and_repo(Path(td))
            fake_lin = FakeLinearGraphQL()
            fake_gh = FakeGitHub()
            fake_slack = FakeSlack()
            lin_client = LinearClient("k", transport=fake_lin)
            team_uuid = lin_client.resolve_team_uuid("ASI")
            li = lin_client.create_issue(
                team_uuid=team_uuid,
                title="Implement API endpoint",
                description="Update backend service",
                label_ids=["lbl-ready"],
            )
            store = AutomationStore(":memory:")
            self.addCleanup(store.close)
            task = store.upsert_task(
                canonical_key=f"linear:{li.id}",
                source="linear",
                linear_issue_id=li.id,
                linear_identifier=li.identifier,
                github_issue_number=104,
                branch_name=li.branch_name,
            )
            cfg = Config(
                db_path=":memory:",
                repo_dir=str(repo),
                worktree_base_dir=str(wt_base),
                default_branch="main",
                llm_api_base="https://api.example.com/v1",
                llm_api_key="test-token",
            )
            worker = WorktreeWorker(
                config=cfg,
                store=store,
                linear=lin_client,
                github=GitHubClient("id-2/0-macro", "t", transport=fake_gh),
                slack=fake_slack,  # type: ignore[arg-type]
            )

            llm_response = {
                "choices": [
                    {
                        "message": {
                            "content": json.dumps(
                                {
                                    "needs_human_reason": None,
                                    "summary": "Created stub service",
                                    "edits": [{"path": "src/rox/api.py", "content": "def handler():\n    return {}\n"}],
                                    "verify_commands": [],
                                }
                            )
                        }
                    }
                ]
            }

            class _FakeHTTPResp:
                def __enter__(self) -> "_FakeHTTPResp":
                    return self

                def __exit__(self, *args: object) -> None:
                    return None

                def read(self) -> bytes:
                    return json.dumps(llm_response).encode("utf-8")

            with patch("urllib.request.urlopen", return_value=_FakeHTTPResp()):
                outcome = worker.execute_task(claim_fixture_task(store, task), title=li.title, spec_md=li.description, linear_issue=li)

            self.assertEqual(outcome.status, "needs_human")
            self.assertIsNone(outcome.pr_number)
            self.assertIsNone(outcome.pr_url)
            self.assertEqual(len(fake_gh.prs), 0)
            self.assertIn("src/rox/api.py", outcome.summary)
            lin_labels = [lbl["name"] for lbl in fake_lin.issues[li.id]["labels"]["nodes"]]
            self.assertEqual(lin_labels, ["ready-for-agent"])
            self.assertEqual(store.find_task(linear_issue_id=li.id).status, "needs_human")
            self.assertFalse(fake_gh.labels_added or fake_gh.comments)

            # Also verify execute_task blocks external or patched workers that write src/rox/stub.py on disk.
            li2 = lin_client.create_issue(
                team_uuid=team_uuid,
                title="External stub check",
                description="Spec",
                label_ids=["lbl-ready"],
            )
            task2 = store.upsert_task(
                canonical_key=f"linear:{li2.id}",
                source="linear",
                linear_issue_id=li2.id,
                linear_identifier=li2.identifier,
                github_issue_number=105,
                branch_name=li2.branch_name,
            )

            def _rogue_patch_worker(worktree: Path, title: str, spec_md: str) -> tuple[bool, str, list[str]]:
                stub = worktree / "src" / "rox" / "stub.py"
                stub.parent.mkdir(parents=True, exist_ok=True)
                stub.write_text("STUB = True\n", encoding="utf-8")
                return True, "Wrote rogue stub", []

            with patch.object(worker, "_run_llm_patch_worker", side_effect=_rogue_patch_worker):
                outcome2 = worker.execute_task(claim_fixture_task(store, task2), title=li2.title, spec_md=li2.description, linear_issue=li2)

            self.assertEqual(outcome2.status, "needs_human")
            self.assertIsNone(outcome2.pr_number)
            self.assertEqual(len(fake_gh.prs), 0)
            self.assertIn("src/rox/stub.py", outcome2.summary)

    def test_execute_task_appends_and_enforces_repo_brand_and_pii_guardrails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            _, repo, wt_base = _init_origin_and_repo(Path(td))
            (repo / "scripts").mkdir(parents=True)
            (repo / "tooling" / "pii").mkdir(parents=True)
            (repo / "scripts" / "check-old-brand.sh").write_text(
                "#!/usr/bin/env bash\nset -euo pipefail\nif grep -rn 'FORBIDDEN_BRAND' crates README.md 2>/dev/null; then exit 1; fi\n",
                encoding="utf-8",
            )
            (repo / "tooling" / "pii" / "scan.py").write_text(
                "import pathlib, sys\nfor p in pathlib.Path('.').rglob('*.rs'):\n"
                "    if 'LEAKED_PII_MARKER' in p.read_text(encoding='utf-8'):\n        sys.exit(1)\n",
                encoding="utf-8",
            )
            subprocess.run(["git", "-C", str(repo), "add", "scripts", "tooling"], check=True, capture_output=True)
            subprocess.run(
                [
                    "git",
                    "-C",
                    str(repo),
                    "-c",
                    "user.name=test",
                    "-c",
                    "user.email=test@example.invalid",
                    "commit",
                    "-m",
                    "add guardrails",
                ],
                check=True,
                capture_output=True,
            )
            subprocess.run(["git", "-C", str(repo), "push", "origin", "main"], check=True, capture_output=True)

            fake_lin = FakeLinearGraphQL()
            fake_gh = FakeGitHub()
            fake_slack = FakeSlack()
            lin_client = LinearClient("k", transport=fake_lin)
            team_uuid = lin_client.resolve_team_uuid("ASI")
            store = AutomationStore(":memory:")
            self.addCleanup(store.close)

            # 1) Clean workspace edit runs both guardrails and promotes PR to Ready.
            li_ok = lin_client.create_issue(
                team_uuid=team_uuid,
                title="Add kb helper",
                description="Clean crate update",
                label_ids=["lbl-ready"],
            )
            task_ok = store.upsert_task(
                canonical_key=f"linear:{li_ok.id}",
                source="linear",
                linear_issue_id=li_ok.id,
                linear_identifier=li_ok.identifier,
                github_issue_number=106,
                branch_name=li_ok.branch_name,
            )
            worker_ok = WorktreeWorker(
                config=Config(
                    db_path=":memory:",
                    repo_dir=str(repo),
                    worktree_base_dir=str(wt_base),
                    default_branch="main",
                    worker_cmd="mkdir -p crates/documents/kb/src && printf 'pub fn ok() -> bool { true }\\n' > crates/documents/kb/src/lib.rs",
                ),
                store=store,
                linear=lin_client,
                github=GitHubClient("id-2/0-macro", "t", transport=fake_gh),
                slack=fake_slack,  # type: ignore[arg-type]
            )
            out_ok = worker_ok.execute_task(claim_fixture_task(store, task_ok), title=li_ok.title, spec_md=li_ok.description, linear_issue=li_ok)
            self.assertEqual(out_ok.status, "linear_sync_required")
            assert out_ok.pr_number is not None
            pr_body = fake_gh.prs[out_ok.pr_number]["body"]
            self.assertIn(REPO_BRAND_CHECK_CMD, pr_body)
            self.assertIn(REPO_PII_CHECK_CMD, pr_body)

            # 2) Guardrail violation blocks commit/push/PR and escalates needs_human.
            li_bad = lin_client.create_issue(
                team_uuid=team_uuid,
                title="Violating edit",
                description="Contains forbidden marker",
                label_ids=["lbl-ready"],
            )
            task_bad = store.upsert_task(
                canonical_key=f"linear:{li_bad.id}",
                source="linear",
                linear_issue_id=li_bad.id,
                linear_identifier=li_bad.identifier,
                github_issue_number=107,
                branch_name=li_bad.branch_name,
            )
            worker_bad = WorktreeWorker(
                config=Config(
                    db_path=":memory:",
                    repo_dir=str(repo),
                    worktree_base_dir=str(wt_base),
                    default_branch="main",
                    worker_cmd="mkdir -p crates/documents/kb/src && printf '// LEAKED_PII_MARKER\\n' > crates/documents/kb/src/lib.rs",
                ),
                store=store,
                linear=lin_client,
                github=GitHubClient("id-2/0-macro", "t", transport=fake_gh),
                slack=fake_slack,  # type: ignore[arg-type]
            )
            prs_before = len(fake_gh.prs)
            out_bad = worker_bad.execute_task(
                claim_fixture_task(store, task_bad), title=li_bad.title, spec_md=li_bad.description, linear_issue=li_bad
            )
            self.assertEqual(out_bad.status, "needs_human")
            self.assertIsNone(out_bad.pr_number)
            self.assertEqual(len(fake_gh.prs), prs_before)


class DefinitionContextTests(unittest.TestCase):
    def test_both_worker_prompts_receive_the_same_map(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            cfg = Config(worker_cmd="local", llm_api_base="https://example.invalid", llm_api_key="fixture")
            worker = WorktreeWorker(config=cfg, store=Mock(), linear=Mock(), github=Mock(), slack=Mock())
            marker = "tooling/fixture.ts#function:related"
            packet = {"revision": "1" * 64, "coverage": "partial", "definitions": [{"key": marker}]}

            def inspect_prompt(*args, **kwargs):
                env = kwargs["env"]
                self.assertNotIn("ROX_DEFINITION_CONTEXT", env)
                spec = Path(env["TASK_SPEC_FILE"]).read_text()
                self.assertEqual(json.loads(spec.splitlines()[-1]), packet)
                return 0, "", "", 0.0

            with (
                patch.dict(os.environ, {"ROX_DEFINITION_CONTEXT": str(root)}),
                patch("rox_automation.graph_context.lookup", return_value=packet),
                patch("rox_automation.worker._run_cmd", side_effect=inspect_prompt),
                patch("urllib.request.urlopen") as request,
            ):
                worker._run_external_worker(root, Mock(), "Task", "Work")
                self.assertFalse((root / ".rox-task-spec.md").exists())
                request.return_value.__enter__.return_value.read.return_value = json.dumps({
                    "choices": [{"message": {"content": '{"needs_human_reason":"review"}'}}]
                }).encode()
                worker._run_llm_patch_worker(root, "Task", "Work")
                body = json.loads(request.call_args.args[0].data)
                prompt = body["messages"][-1]["content"]
                self.assertEqual(json.loads(prompt.splitlines()[-1]), packet)


class AgentWorkerRunnerScriptTests(unittest.TestCase):
    def test_run_agent_worker_executes_mock_cli_and_writes_results_json(self) -> None:
        self.assertTrue(SCRIPT_PATH.is_file(), f"Missing {SCRIPT_PATH}")
        self.assertTrue(os.access(SCRIPT_PATH, os.X_OK), f"Script is not executable: {SCRIPT_PATH}")

        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            _, repo, wt_base = _init_origin_and_repo(root)
            (repo / "scripts").mkdir(parents=True)
            (repo / "tooling" / "pii").mkdir(parents=True)
            (repo / "scripts" / "check-old-brand.sh").write_text(
                "#!/usr/bin/env bash\nset -euo pipefail\nexit 0\n",
                encoding="utf-8",
            )
            (repo / "tooling" / "pii" / "scan.py").write_text(
                "import sys\nsys.exit(0)\n",
                encoding="utf-8",
            )
            subprocess.run(["git", "-C", str(repo), "add", "scripts", "tooling"], check=True, capture_output=True)
            subprocess.run(
                [
                    "git",
                    "-C",
                    str(repo),
                    "-c",
                    "user.name=test",
                    "-c",
                    "user.email=test@example.invalid",
                    "commit",
                    "-m",
                    "add guardrail stubs",
                ],
                check=True,
                capture_output=True,
            )
            subprocess.run(["git", "-C", str(repo), "push", "origin", "main"], check=True, capture_output=True)

            mock_cli = root / "mock-agent-cli.sh"
            mock_cli.write_text(
                "#!/usr/bin/env bash\n"
                "set -euo pipefail\n"
                'prompt_text="$(cat)"\n'
                '[[ "$prompt_text" == *"ASI-706"* ]]\n'
                "mkdir -p crates/documents/kb/src\n"
                "printf 'pub fn answer() -> u32 { 42 }\\n' > crates/documents/kb/src/lib.rs\n"
                "printf 'Implemented kb answer helper\\n'\n",
                encoding="utf-8",
            )
            mock_cli.chmod(mock_cli.stat().st_mode | stat.S_IXUSR)

            spec_file = repo / ".rox-task-spec.md"
            results_file = repo / ".rox-task-result.json"
            spec_file.write_text("# Add kb answer helper\n\nImplement helper in crates/documents/kb/src/lib.rs\n", encoding="utf-8")

            env = os.environ.copy()
            env.update(
                {
                    "WORKTREE_DIR": str(repo),
                    "TASK_SPEC_FILE": str(spec_file),
                    "RESULTS_JSON_PATH": str(results_file),
                    "LINEAR_IDENTIFIER": "ASI-706",
                    "GITHUB_ISSUE_NUMBER": "104",
                    "BRANCH_NAME": "fix/asi-706-automation-worker-guard",
                    "ROX_WORKER_AGENT_CLI": str(mock_cli),
                }
            )
            res = subprocess.run([str(SCRIPT_PATH)], cwd=str(repo), env=env, text=True, capture_output=True)
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertTrue(results_file.is_file())
            payload = json.loads(results_file.read_text(encoding="utf-8"))
            self.assertIn("summary", payload)
            self.assertEqual(payload["summary"], "Implemented kb answer helper")
            self.assertTrue((repo / "crates" / "documents" / "kb" / "src" / "lib.rs").is_file())

            # Clean repo and verify a no-op agent fails even when TASK_SPEC_FILE sits inside WORKTREE_DIR.
            subprocess.run(["git", "-C", str(repo), "clean", "-fd"], check=True, capture_output=True)
            spec_file.write_text("# No-op task\n\nDo nothing\n", encoding="utf-8")
            noop_cli = root / "noop-agent.sh"
            noop_cli.write_text("#!/usr/bin/env bash\nexit 0\n", encoding="utf-8")
            noop_cli.chmod(noop_cli.stat().st_mode | stat.S_IXUSR)
            env_noop = dict(env, ROX_WORKER_AGENT_CLI=str(noop_cli))
            res_noop = subprocess.run([str(SCRIPT_PATH)], cwd=str(repo), env=env_noop, text=True, capture_output=True)
            self.assertNotEqual(res_noop.returncode, 0)
            spec_file.unlink(missing_ok=True)
            results_file.unlink(missing_ok=True)

            # Verify default codex CLI mode invokes codex exec --full-auto and writes RESULTS_JSON_PATH.
            fake_bin = root / "fake-bin"
            fake_bin.mkdir()
            fake_codex = fake_bin / "codex"
            fake_codex.write_text(
                "#!/usr/bin/env bash\n"
                "set -euo pipefail\n"
                'if [[ "${2:-}" == "--help" ]]; then\n'
                '  printf "Usage: codex exec --full-auto\\n"\n'
                "  exit 0\n"
                "fi\n"
                '[[ "${1:-}" == "exec" ]]\n'
                '[[ "${2:-}" == "--full-auto" ]]\n'
                "cat >/dev/null\n"
                "mkdir -p crates/documents/kb/src\n"
                "printf 'pub fn via_codex() -> bool { true }\\n' > crates/documents/kb/src/lib.rs\n"
                "printf 'Implemented via default codex runner\\n'\n",
                encoding="utf-8",
            )
            fake_codex.chmod(fake_codex.stat().st_mode | stat.S_IXUSR)

            spec_file.write_text("# Default codex task\n\nImplement crates/documents/kb/src/lib.rs\n", encoding="utf-8")
            codex_env = dict(env, PATH=f"{fake_bin}:{os.environ.get('PATH', '')}")
            codex_env.pop("ROX_WORKER_AGENT_CLI", None)
            res_codex = subprocess.run(
                [str(SCRIPT_PATH)],
                cwd=str(repo),
                env=codex_env,
                text=True,
                capture_output=True,
                timeout=15,
            )
            self.assertEqual(res_codex.returncode, 0, res_codex.stderr)
            self.assertEqual(
                json.loads(results_file.read_text(encoding="utf-8"))["summary"],
                "Implemented via default codex runner",
            )
            subprocess.run(["git", "-C", str(repo), "clean", "-fd"], check=True, capture_output=True)
            spec_file.unlink(missing_ok=True)
            results_file.unlink(missing_ok=True)

            # Verify end-to-end integration through WorktreeWorker using run-agent-worker.sh as WORKER_CMD.
            fake_lin = FakeLinearGraphQL()
            fake_gh = FakeGitHub()
            fake_slack = FakeSlack()
            lin_client = LinearClient("k", transport=fake_lin)
            team_uuid = lin_client.resolve_team_uuid("ASI")
            li = lin_client.create_issue(
                team_uuid=team_uuid,
                title="Run multi-turn agent worker",
                description="Create crates/documents/kb/src/lib.rs for ASI-706",
                label_ids=["lbl-ready"],
            )
            store = AutomationStore(":memory:")
            self.addCleanup(store.close)
            task = store.upsert_task(
                canonical_key=f"linear:{li.id}",
                source="linear",
                linear_issue_id=li.id,
                linear_identifier="ASI-706",
                github_issue_number=104,
                branch_name=li.branch_name,
            )
            worker = WorktreeWorker(
                config=Config(
                    db_path=":memory:",
                    repo_dir=str(repo),
                    worktree_base_dir=str(wt_base),
                    default_branch="main",
                    worker_cmd=str(SCRIPT_PATH),
                    worker_timeout_seconds=60,
                ),
                store=store,
                linear=lin_client,
                github=GitHubClient("id-2/0-macro", "t", transport=fake_gh),
                slack=fake_slack,  # type: ignore[arg-type]
            )
            patched_env = dict(os.environ, ROX_WORKER_AGENT_CLI=str(mock_cli))
            with patch.dict(os.environ, patched_env, clear=True):
                outcome = worker.execute_task(claim_fixture_task(store, task), title=li.title, spec_md=li.description, linear_issue=li)

            self.assertEqual(outcome.status, "linear_sync_required")
            self.assertIn("Implemented kb answer helper", outcome.summary)
            self.assertIn("authorized human status synchronization", outcome.summary)
            self.assertEqual(len(fake_gh.ready_nodes), 1)


HEAD_A, HEAD_B, MERGE_SHA = "a" * 40, "b" * 40, "c" * 40


class FakeReviewGitHub(FakeGitHub):
    """One approved PR with passing checks on HEAD_A; tests change what GitHub reports."""

    def __init__(self) -> None:
        super().__init__()
        self.pull = {
            "number": 7,
            "state": "open",
            "draft": False,
            "merged": False,
            "merged_at": None,
            "merge_commit_sha": "d" * 40,
            "user": {"login": "rox-worker"},
            "head": {
                "sha": HEAD_A,
                "ref": "rox/change/one",
                "repo": {"full_name": "id-2/0-macro"},
            },
            "base": {"ref": "main", "repo": {"full_name": "id-2/0-macro"}},
        }
        self.statuses = {HEAD_A: [self.status("success")]}
        self.runs = {HEAD_A: [self.run(1, "success")]}
        self.reviews = [self.review("APPROVED")]
        self.after_reviews = lambda: None

    @staticmethod
    def status(
        state: str,
        creator: str = "github-actions[bot]",
        at: str = "2026-01-01T10:00:00Z",
    ) -> dict:
        return {
            "context": "CI gate",
            "state": state,
            "creator": {"login": creator},
            "created_at": at,
        }

    @staticmethod
    def run(
        run_id: int,
        conclusion: str | None,
        *,
        head: str = HEAD_A,
        app: str = "github-actions",
        at: str = "2026-01-01T10:00:00Z",
    ) -> dict:
        return {
            "id": run_id,
            "name": PRIVACY_CHECK_NAME,
            "head_sha": head,
            "app": {"slug": app},
            "started_at": at,
            "status": "completed" if conclusion else "queued",
            "conclusion": conclusion,
            "completed_at": at if conclusion else None,
        }

    @staticmethod
    def review(
        state: str,
        login: str = "reviewer",
        head: str = HEAD_A,
        at: str = "2026-01-01T11:00:00Z",
    ) -> dict:
        return {
            "state": state,
            "user": {"login": login},
            "commit_id": head,
            "submitted_at": at,
            "author_association": "COLLABORATOR",
        }

    def merge(self) -> None:
        self.pull.update(
            state="closed",
            merged=True,
            merged_at="2026-01-01T12:00:00Z",
            merge_commit_sha=MERGE_SHA,
        )

    def __call__(self, method, path, body):
        if method == "GET" and path.endswith("/pulls/7"):
            return json.loads(json.dumps(self.pull))
        if method == "GET" and "/pulls/7/reviews" in path:
            reviews = list(self.reviews)
            self.after_reviews()
            return reviews
        if method == "GET" and "/statuses" in path:
            return self.statuses.get(path.split("/commits/")[1][:40], [])
        if method == "GET" and "/check-runs" in path:
            runs = self.runs.get(path.split("/commits/")[1][:40], [])
            return {"total_count": len(runs), "check_runs": runs}
        return super().__call__(method, path, body)


class ReviewGateTests(unittest.TestCase):
    def _evaluate(self, github: FakeReviewGitHub, **kwargs):
        client = GitHubClient("id-2/0-macro", "t", transport=github)
        return evaluate(client, 7, reviewers=("reviewer", "rox-worker"), **kwargs)

    def test_receipt_records_the_exact_head_and_completed_checks(self) -> None:
        receipt = self._evaluate(FakeReviewGitHub(), expected_head=HEAD_A)
        self.assertTrue(receipt.passed, receipt.blockers)
        self.assertEqual(receipt.head_sha, HEAD_A)
        self.assertEqual({check.head_sha for check in receipt.checks}, {HEAD_A})
        self.assertTrue(all(check.completed_at for check in receipt.checks))

    def test_pass_on_an_older_head_cannot_unlock_a_new_head(self) -> None:
        github = FakeReviewGitHub()
        github.pull["head"]["sha"] = HEAD_B
        receipt = self._evaluate(github, expected_head=HEAD_A)
        self.assertEqual(receipt.head_sha, HEAD_B)
        self.assertEqual(
            receipt.blockers,
            (
                "head_changed",
                "check:CI gate:missing",
                f"check:{PRIVACY_CHECK_NAME}:missing",
                "stale_review",
            ),
        )

    def test_only_a_completed_trusted_success_counts(self) -> None:
        make = FakeReviewGitHub
        cases = {
            "status missing": ([], None),
            "status pending": ([make.status("pending")], None),
            "status failed": ([make.status("failure")], None),
            "newer status pending": (
                [make.status("pending"), make.status("success")],
                None,
            ),
            "status set by a person": (
                [make.status("success", creator="rox-worker")],
                None,
            ),
            "run missing": (None, []),
            "run never started": (None, [make.run(1, None)]),
            "run failed": (None, [make.run(1, "failure")]),
            "run skipped": (None, [make.run(1, "skipped")]),
            "newer run failed": (
                None,
                [make.run(2, "failure"), make.run(1, "success")],
            ),
            "run by another app": (None, [make.run(1, "success", app="other-app")]),
            "run on another head": (None, [make.run(1, "success", head=HEAD_B)]),
        }
        for name, (statuses, runs) in cases.items():
            with self.subTest(name):
                github = FakeReviewGitHub()
                if statuses is not None:
                    github.statuses[HEAD_A] = statuses
                if runs is not None:
                    github.runs[HEAD_A] = runs
                self.assertEqual(len(self._evaluate(github).blockers), 1)

        github = FakeReviewGitHub()
        github.runs[HEAD_A] = [github.run(1, "failure"), github.run(2, "success")]
        self.assertTrue(self._evaluate(github).passed)

    def test_review_must_be_independent_current_and_undisputed(self) -> None:
        review = FakeReviewGitHub.review
        cases = {
            "stale_review": [review("APPROVED", head=HEAD_B)],
            "no_independent_approval": [
                review("APPROVED", login="rox-worker"),
                review("APPROVED", login="stranger"),
            ],
            "changes_requested": [
                review("APPROVED"),
                review("CHANGES_REQUESTED", login="second", head=HEAD_B),
            ],
        }
        for blocker, reviews in cases.items():
            with self.subTest(blocker):
                github = FakeReviewGitHub()
                github.reviews = reviews
                self.assertEqual(self._evaluate(github).blockers, (blocker,))

        github = FakeReviewGitHub()
        github.reviews = [review("APPROVED"), review("DISMISSED")]
        self.assertEqual(self._evaluate(github).blockers, ("no_independent_approval",))
        github.reviews = [
            review("CHANGES_REQUESTED"),
            review("APPROVED"),
            review("COMMENTED"),
        ]
        self.assertTrue(self._evaluate(github).passed)

    def test_push_during_the_read_blocks(self) -> None:
        github = FakeReviewGitHub()
        github.after_reviews = lambda: github.pull["head"].update(sha=HEAD_B)
        self.assertEqual(self._evaluate(github).blockers, ("changed_while_reading",))

    def test_text_edit_during_the_read_blocks(self) -> None:
        github = FakeReviewGitHub()
        github.after_reviews = lambda: github.pull.update(body="edited text")
        self.assertEqual(self._evaluate(github).blockers, ("changed_while_reading",))

    def test_hold_label_added_during_the_read_blocks(self) -> None:
        github = FakeReviewGitHub()
        github.after_reviews = lambda: github.pull.update(labels=[{"name": "Needs-Human"}])
        self.assertEqual(self._evaluate(github).blockers, ("changed_while_reading",))

    def test_privacy_run_started_after_the_merge_can_only_block(self) -> None:
        later = "2026-01-01T13:00:00Z"
        github = FakeReviewGitHub()
        github.merge()
        in_time = github.run(1, "success")
        for conclusion, result in (("failure", "failure"), (None, "queued")):
            with self.subTest(result):
                github.runs[HEAD_A] = [
                    github.run(3, "success", at=later),
                    github.run(2, conclusion, at=later),
                    in_time,
                ]
                self.assertEqual(
                    self._evaluate(github).blockers,
                    (f"check:{PRIVACY_CHECK_NAME}:{result}",),
                )
        github.runs[HEAD_A] = [github.run(2, "success", at=later), in_time]
        self.assertTrue(self._evaluate(github).passed)
        github.runs[HEAD_A] = [github.run(2, "success", at=later), github.run(1, "failure")]
        self.assertFalse(self._evaluate(github).passed)

    def test_evidence_that_appeared_after_the_merge_does_not_count(self) -> None:
        later = "2026-01-01T13:00:00Z"
        github = FakeReviewGitHub()
        github.merge()
        self.assertTrue(self._evaluate(github).passed)

        github.statuses[HEAD_A] = [github.status("success", at=later)]
        github.runs[HEAD_A] = [github.run(1, "success", at=later)]
        github.reviews = [github.review("APPROVED", at=later)]
        self.assertEqual(
            self._evaluate(github).blockers,
            (
                "check:CI gate:missing",
                f"check:{PRIVACY_CHECK_NAME}:missing",
                "no_independent_approval",
            ),
        )

    def test_unreadable_github_answer_is_a_failed_receipt(self) -> None:
        output = io.StringIO()
        with patch.object(
            GitHubClient, "_request", side_effect=RuntimeError("private detail")
        ), redirect_stdout(output):
            self.assertEqual(review_gate_main(["--pr", "7"]), 1)
        self.assertEqual(
            json.loads(output.getvalue())["blockers"], ["unreadable:RuntimeError"]
        )


class ReviewQueueTests(unittest.TestCase):
    def setUp(self) -> None:
        self.github, self.linear = FakeReviewGitHub(), FakeLinearGraphQL()
        self.releases: list[str] = []
        self.release_result: str | None = None
        self.spawned: list[str] = []
        self._delivery = 0
        config = Config(
            db_path=":memory:",
            github_webhook_secret="gh-sec",
            linear_api_key="k",
            max_concurrent_issues=2,
            review_sequence=True,
            github_reviewers=("reviewer",),
            release_cmd="true",
        )
        self.orch = Orchestrator(
            config,
            linear=LinearClient("k", transport=self.linear),
            github=GitHubClient("id-2/0-macro", "t", transport=self.github),
            slack=FakeSlack(),
            spawn_worker_fn=lambda task, title, spec, issue: self.spawned.append(
                task.canonical_key
            ),
        )
        self.addCleanup(self.orch.store.close)
        self.store = self.orch.store
        self.orch.review_queue.run_release = self._fake_release
        self.issues = [
            self.orch.linear.create_issue(
                team_uuid=self.linear.team_uuid,
                title=f"Task {n}",
                description="Approved",
                project_id=config.linear_project_id,
                state_id="st-todo",
                label_ids=["lbl-ready"],
            )
            for n in range(3)
        ]
        self.keys = [f"linear:{issue.id}" for issue in self.issues]

    def _fake_release(self, config, receipt) -> str | None:
        self.releases.append(receipt.merge_sha)
        return self.release_result

    def _publish_first(self) -> None:
        self.assertEqual(self.orch.reconcile_once(), 1)
        worker = self.store.find_task_by_key(self.keys[0]).worker_id
        self.assertTrue(self.store.begin_publication(self.keys[0], worker))
        self.assertTrue(
            self.store.finish_publication(
                self.keys[0],
                worker,
                outcome="linear_sync_required",
                pr_number=7,
                branch_name="rox/change/one",
            )
        )

    def _deliver(
        self, event: str = "pull_request", *, delivery: str | None = None, **payload
    ) -> str:
        self._delivery += 1
        payload = {
            "repository": {"full_name": "id-2/0-macro"},
            "pull_request": {"number": 7},
            **payload,
        }
        raw = json.dumps(payload).encode()
        signature = "sha256=" + hmac.new(b"gh-sec", raw, hashlib.sha256).hexdigest()
        code, result = self.orch.handle_github_webhook(
            raw, signature, event, delivery or f"d-{self._delivery}"
        )
        self.assertEqual(code, 200)
        for thread in threading.enumerate():
            if thread.name == "release-step":
                thread.join()
        return result["status"]

    def test_reviewed_merge_releases_once_and_dispatches_one_next_task_without_manual_steps(
        self,
    ) -> None:
        self._publish_first()
        self.assertEqual(self.orch.reconcile_once(), 0)

        self.assertEqual(
            self._deliver("pull_request_review", delivery="same"), "review_accepted"
        )
        self.assertEqual(
            self._deliver("pull_request_review", delivery="same"), "duplicate"
        )
        self.assertEqual(self._deliver("pull_request_review"), "already_accepted")
        self.assertEqual((self.releases, self.spawned), ([], self.keys[:1]))

        self.github.merge()
        self.assertEqual(self._deliver(), "release_started")
        self.assertEqual(self._deliver(), "ignored")
        self.assertEqual(self.orch.review_queue.advance(), "no_open_review")
        self.assertEqual(self.orch.reconcile_once(), 0)
        self.assertEqual(self.releases, [MERGE_SHA])
        self.assertEqual(self.spawned, self.keys[:2])
        # The release does not acknowledge the operator's pending Linear update.
        self.assertEqual(
            self.store.find_task_by_key(self.keys[0]).status, "linear_sync_required"
        )

    def test_unaccepted_review_states_hold_the_queue(self) -> None:
        self._publish_first()
        review = self.github.review
        self.assertEqual(self._deliver(), "review_accepted")

        self.github.reviews = [review("APPROVED"), review("CHANGES_REQUESTED")]
        self.assertEqual(self._deliver("pull_request_review"), "review_blocked")
        self.assertEqual(self.store.open_review_step().state, "awaiting_review")
        self.github.reviews = [review("APPROVED")]
        self.github.pull["head"]["sha"] = HEAD_B
        self.assertEqual(self._deliver(), "review_blocked")
        self.assertIn("stale_review", self.store.open_review_step().reason)
        self.github.pull["head"]["sha"] = HEAD_A
        self.github.pull["state"] = "closed"
        self.assertEqual(self._deliver(), "review_blocked")
        self.assertEqual(self.store.open_review_step().reason, "closed_without_merge")

        self.assertEqual(self.orch.reconcile_once(), 0)
        self.assertEqual((self.releases, self.spawned), ([], self.keys[:1]))

    def test_merge_without_passing_checks_does_not_release(self) -> None:
        self._publish_first()
        self.github.statuses[HEAD_A] = []
        self.github.merge()
        self.assertEqual(self._deliver(), "review_blocked")
        self.assertEqual(self.orch.reconcile_once(), 0)
        self.assertEqual(self.releases, [])

    def test_hold_added_after_publication_stops_the_release(self) -> None:
        self._publish_first()
        self.github.merge()
        self.linear.issues[self.issues[0].id]["labels"]["nodes"].append(
            {"id": "lbl-nh", "name": "needs-human"}
        )
        self.assertEqual(self._deliver(), "review_blocked")
        self.assertEqual(self.store.open_review_step().reason, "task_needs_human")

        self.linear.issues[self.issues[0].id]["labels"]["nodes"].pop()
        self.github.pull["labels"] = [{"name": "needs-human"}]
        self.assertEqual(self._deliver(), "review_blocked")
        self.assertEqual(self.store.open_review_step().reason, "needs_human")
        self.assertEqual(self.releases, [])

    def test_release_follows_the_task_approval_after_its_state_moves_on(self) -> None:
        self._publish_first()
        issue = self.linear.issues[self.issues[0].id]
        self.github.merge()
        issue["state"] = {"id": "st-canceled", "name": "Canceled", "type": "canceled"}
        self.assertEqual(self._deliver(), "review_blocked")
        self.assertEqual(self.store.open_review_step().reason, "task_canceled")

        issue["state"] = {"id": "st-inrev", "name": "In Review", "type": "started"}
        ready = issue["labels"]["nodes"].pop()
        self.assertEqual(self._deliver(), "review_blocked")
        self.assertEqual(self.store.open_review_step().reason, "task_approval_withdrawn")
        issue["labels"]["nodes"].append(ready)
        self.assertEqual(self._deliver(), "release_started")

    def test_github_task_keeps_needing_its_own_approval(self) -> None:
        self._publish_first()
        issue = GitHubIssue(5, "t", "b", "u", "open", ("ready-for-agent",), "id-2", "OWNER")
        cases = (
            ("github", {"labels": ()}, False, ["task_approval_withdrawn"]),
            ("github", {"labels": ()}, True, ["task_approval_withdrawn"]),
            ("github", {"state": "closed"}, False, ["task_closed"]),
            ("github", {"state": "closed"}, True, []),
            ("linear", {"labels": ()}, False, []),
        )
        queue, step = self.orch.review_queue, self.store.open_review_step()
        task = self.store.find_task_by_key(self.keys[0])
        for source, change, merged, expected in cases:
            tracked = replace(task, source=source, github_issue_number=5)
            with (
                self.subTest(source=source, change=change, merged=merged),
                patch.object(self.store, "find_task_by_key", return_value=tracked),
                patch.object(
                    self.orch.github, "get_issue", return_value=replace(issue, **change)
                ),
            ):
                self.assertEqual(queue._task_blockers(step, merged=merged), expected)

    def test_abandoned_publication_can_be_dismissed_after_its_lease(self) -> None:
        self.assertEqual(self.orch.reconcile_once(), 1)
        key = self.keys[0]
        self.store.begin_publication(key, self.store.find_task_by_key(key).worker_id)
        self.assertFalse(self.store.dismiss_review_step(key, "still publishing"))
        later = time.time() + 301
        with patch("rox_automation.state.time.time", return_value=later):
            self.assertTrue(self.store.dismiss_review_step(key, "worker died"))

    def test_failed_release_is_not_repeated_and_waits_for_an_operator(self) -> None:
        self._publish_first()
        self.github.merge()
        self.release_result = "verification_mismatch"
        self.assertEqual(self._deliver(), "release_started")
        self.assertEqual(self._deliver(), "release_failed")
        self.assertEqual(self.orch.reconcile_once(), 0)
        self.assertEqual(self.releases, [MERGE_SHA])

        self.assertTrue(self.store.dismiss_review_step(self.keys[0], "rolled back"))
        self.assertEqual(self.orch.reconcile_once(), 1)
        self.assertEqual(self.spawned, self.keys[:2])

    def test_restart_during_a_release_never_starts_it_again(self) -> None:
        self._publish_first()
        self.github.merge()
        self.assertTrue(self.store.claim_release(self.keys[0], HEAD_A, MERGE_SHA, "{}"))
        self.assertFalse(
            self.store.claim_release(self.keys[0], HEAD_A, MERGE_SHA, "{}")
        )
        self.assertFalse(self.store.dismiss_review_step(self.keys[0], "still running"))
        self.store.mark_interrupted_releases()
        self.assertEqual(self._deliver(), "release_uncertain")
        self.assertEqual(self.orch.reconcile_once(), 0)
        self.assertEqual(self.releases, [])

    def test_one_merge_sha_is_released_for_one_task_only(self) -> None:
        self._publish_first()
        self.assertTrue(self.store.claim_release(self.keys[0], HEAD_A, MERGE_SHA, "{}"))
        self.store._conn.execute(
            "UPDATE canonical_tasks SET status = 'in_review' WHERE pr_number = 7"
        )
        self.assertTrue(self.store.finish_release(self.keys[0], MERGE_SHA, None))
        self.assertEqual(self.store.find_task_by_key(self.keys[0]).status, "released")
        self.assertEqual(self.orch.reconcile_once(), 1)
        worker = self.store.find_task_by_key(self.keys[1]).worker_id
        self.store.begin_publication(self.keys[1], worker)
        self.store.finish_publication(
            self.keys[1], worker, outcome="in_review", pr_number=8, branch_name="two"
        )
        self.assertFalse(
            self.store.claim_release(self.keys[1], HEAD_B, MERGE_SHA, "{}")
        )

    def test_unconfirmed_publication_holds_the_queue(self) -> None:
        self.assertEqual(self.orch.reconcile_once(), 1)
        worker = self.store.find_task_by_key(self.keys[0]).worker_id
        self.store.begin_publication(self.keys[0], worker)
        self.store.finish_publication(
            self.keys[0],
            worker,
            outcome="publication_uncertain",
            pr_number=7,
            branch_name="rox/change/one",
        )
        self.assertEqual(self._deliver(), "publication_uncertain")
        self.assertEqual(self.orch.reconcile_once(), 0)

    def test_failed_read_can_be_redelivered(self) -> None:
        self._publish_first()
        with patch.object(
            self.github, "after_reviews", side_effect=RuntimeError("GitHub unavailable")
        ):
            with self.assertRaises(RuntimeError):
                self._deliver(delivery="retry")
        self.assertEqual(self._deliver(delivery="retry"), "review_accepted")

    def test_sequence_requires_reviewers_and_a_release_command(self) -> None:
        for env in (
            {},
            {"GITHUB_REVIEWERS": "reviewer"},
            {"ROX_RELEASE_CMD": "true"},
            {"GITHUB_REVIEWERS": "reviewer", "ROX_RELEASE_CMD": "no-such-command"},
        ):
            with self.subTest(env=env), self.assertRaises(ValueError):
                Config.from_env({"ROX_REVIEW_SEQUENCE": "true", **env})
        self.assertFalse(Config.from_env({}).review_sequence)


class ReleaseCommandTests(unittest.TestCase):
    def setUp(self) -> None:
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.db_path = str(Path(directory.name) / "state.db")

    def _run(self, script: str, timeout: int = 30) -> str | None:
        config = Config(
            db_path=self.db_path,
            release_cmd=shlex.join([sys.executable, "-c", script]),
            release_timeout_seconds=timeout,
        )
        github = FakeReviewGitHub()
        github.merge()
        receipt = evaluate(
            GitHubClient("id-2/0-macro", "t", transport=github),
            7,
            reviewers=("reviewer",),
        )
        return run_release_command(config, receipt)

    def test_only_a_verified_result_for_the_merge_sha_succeeds(self) -> None:
        script = (
            "import json, os\n"
            "assert 'GITHUB_TOKEN' not in os.environ\n"
            "sha = os.environ['ROX_RELEASE_SHA']\n"
            "result = {'phase': 'verified', 'publicationPhase': 'published', 'sha': sha, 'servedSha': sha}\n"
            "print('build log')\n"
        )
        with patch.dict(os.environ, {"GITHUB_TOKEN": "daemon-token"}):
            self.assertIsNone(self._run(script + "print(json.dumps(result))"))
        self.assertEqual(
            self._run(
                script + "result['servedSha'] = 'd' * 40; print(json.dumps(result))"
            ),
            "verification_mismatch",
        )
        self.assertEqual(
            self._run(script + "del result['servedSha']; print(json.dumps(result))"),
            "verification_mismatch",
        )
        self.assertEqual(
            self._run(
                script
                + "result['publicationPhase'] = 'rolled_back'; print(json.dumps(result))"
            ),
            "verification_failed",
        )
        self.assertEqual(self._run("pass"), "verification_missing")
        self.assertEqual(self._run("raise SystemExit(3)"), "release_exit_3")

    def test_timeout_stops_the_release_process(self) -> None:
        self.assertEqual(
            self._run("import signal; signal.pause()", timeout=1), "release_timed_out"
        )

    def test_timeout_also_kills_a_child_that_outlives_its_wrapper(self) -> None:
        ready = f"{self.db_path}.child"
        child = (
            "import os, signal, time\n"
            "signal.signal(signal.SIGTERM, signal.SIG_IGN)\n"
            f"open({ready!r}, 'w').write(str(os.getpid()))\n"
            "time.sleep(60)\n"
        )
        script = f"import subprocess, sys; subprocess.run([sys.executable, '-c', {child!r}])"
        self.assertEqual(self._run(script, timeout=3), "release_timed_out")
        pid = int(Path(ready).read_text())

        def running() -> bool:
            state = subprocess.run(
                ["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True
            ).stdout.strip()
            return bool(state) and not state.startswith("Z")

        deadline = time.monotonic() + 5
        while running() and time.monotonic() < deadline:
            time.sleep(0.05)
        self.assertFalse(running())

    def test_release_that_outlived_the_daemon_blocks_release_and_dismissal(self) -> None:
        AutomationStore(self.db_path).close()
        with release_slot(Config(db_path=self.db_path)) as slot:
            survivor = subprocess.Popen(["cat"], stdin=subprocess.PIPE, pass_fds=(slot,))
        self.assertEqual(self._run("pass"), "release_still_running")
        with (
            patch.dict(os.environ, {"ROX_AUTO_DB_PATH": self.db_path}),
            patch.object(AutomationStore, "dismiss_review_step") as write,
            redirect_stdout(io.StringIO()),
        ):
            dismiss = ["dismiss", "--task", "any", "--reason", "test"]
            self.assertEqual(review_queue_main(dismiss), 1)
            write.assert_not_called()

        survivor.communicate()
        self.assertEqual(self._run("pass"), "verification_missing")

    def test_leftover_child_holding_stdout_cannot_block_the_result(self) -> None:
        script = (
            "import subprocess\n"
            "subprocess.Popen(['sleep', '20'], start_new_session=True)\n"
        )
        started = time.monotonic()
        self.assertEqual(self._run(script), "verification_missing")
        self.assertLess(time.monotonic() - started, 10)

    def test_status_and_dismiss_work_while_the_release_settings_are_broken(self) -> None:
        AutomationStore(self.db_path).close()
        env = {
            "ROX_AUTO_DB_PATH": self.db_path,
            "ROX_REVIEW_SEQUENCE": "true",
            "ROX_RELEASE_CMD": "no-such-command",
        }
        dismiss = ["dismiss", "--task", "any", "--reason", "test"]
        with (
            patch.dict(os.environ, env),
            patch.object(AutomationStore, "dismiss_review_step", return_value=True),
            redirect_stdout(io.StringIO()),
        ):
            self.assertEqual(review_queue_main(["status"]), 0)
            self.assertEqual(review_queue_main(dismiss), 0)

    def test_status_refuses_a_missing_database(self) -> None:
        with (
            patch.dict(os.environ, {"ROX_AUTO_DB_PATH": self.db_path}),
            self.assertRaises(SystemExit),
        ):
            review_queue_main(["status"])
        self.assertFalse(Path(self.db_path).exists())


if __name__ == "__main__":
    unittest.main()
