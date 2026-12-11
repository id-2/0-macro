import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
REBRAND_DIR = HERE if (HERE / "apply.py").is_file() else HERE.parent / "rox_rebrand"
for p in (HERE, REBRAND_DIR):
    if str(p) not in sys.path:
        sys.path.insert(0, str(p))

from agent_fixer import LLMClient  # noqa: E402
from apply import run_engine  # noqa: E402
from changelog_ru import ChangeEntry, classify_product_surface, render_changelog_ru, translate_entries_to_russian  # noqa: E402
from daily_sync import execute_sync  # noqa: E402
from slack_reporter import SlackSyncReporter  # noqa: E402


def git(cwd: Path, *args: str) -> str:
    res = subprocess.run(
        ["git", "-C", str(cwd), *args],
        check=True,
        capture_output=True,
        text=True,
        env={
            "PATH": "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin",
            "GIT_AUTHOR_NAME": "Test",
            "GIT_AUTHOR_EMAIL": "anti@mail.com",
            "GIT_COMMITTER_NAME": "Test",
            "GIT_COMMITTER_EMAIL": "anti@mail.com",
        },
    )
    return res.stdout.strip()


class DailySyncPipelineTests(unittest.TestCase):
    def test_rebrand_normalized_upstream_edit_merges_cleanly_into_deep_rebranded_rox(self):
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            up_work = tmp / "upstream_work"
            up_bare = tmp / "upstream.git"
            rox_work = tmp / "rox_work"
            rox_bare = tmp / "rox.git"

            up_bare.mkdir()
            rox_bare.mkdir()
            git(up_bare, "init", "--bare", "--initial-branch=main")
            git(rox_bare, "init", "--bare", "--initial-branch=main")
            git(up_bare, "config", "uploadpack.allowFilter", "true")
            git(rox_bare, "config", "uploadpack.allowFilter", "true")

            up_work.mkdir()
            git(up_work, "init", "--initial-branch=main")
            (up_work / "crates" / "macro_auth" / "src").mkdir(parents=True)
            (up_work / "crates" / "macro_auth" / "Cargo.toml").write_text(
                '[package]\nname = "macro_auth"\nversion = "0.1.0"\n', encoding="utf-8"
            )
            (up_work / "crates" / "macro_auth" / "src" / "lib.rs").write_text(
                "pub struct MacroAuth {\n    pub version: u32,\n}\n", encoding="utf-8"
            )
            git(up_work, "add", "-A")
            git(up_work, "commit", "-m", "feat: initial upstream (#100)")
            base_sha = git(up_work, "rev-parse", "HEAD")
            git(up_work, "push", str(up_bare), "main:main")

            git(tmp, "clone", str(up_bare), str(rox_work))
            run_engine(rox_work, check_only=False)
            (rox_work / "crates" / "rox_auth" / "src" / "rox_account.rs").write_text(
                "pub fn rox_only_feature() -> &'static str { \"rox\" }\n", encoding="utf-8"
            )
            git(rox_work, "add", "-A")
            git(rox_work, "commit", "-m", "feat(rox): deep rebrand and rox_account (#1)")
            git(rox_work, "push", str(rox_bare), "main:main")
            git(rox_work, "push", str(rox_bare), f"{base_sha}:refs/heads/upstream/main")

            (up_work / "crates" / "macro_auth" / "src" / "lib.rs").write_text(
                "pub struct MacroAuth {\n    pub version: u32,\n}\n"
                "pub struct MacroSession {\n    pub active: bool,\n}\n",
                encoding="utf-8",
            )
            git(up_work, "add", "-A")
            git(up_work, "commit", "-m", "feat(auth): add MacroSession in upstream (#101)")
            new_up_sha = git(up_work, "rev-parse", "HEAD")
            git(up_work, "push", str(up_bare), "main:main")

            report_dir = tmp / "reports"
            disabled_slack = SlackSyncReporter(None, enabled=False)
            disabled_llm = LLMClient(provider="disabled", api_base="", api_key="", model="", source="test")
            code, receipt = execute_sync(
                rox_remote=f"file://{rox_bare}",
                upstream_remote=f"file://{up_bare}",
                target_branch="main",
                mirror_branch="upstream/main",
                report_dir=report_dir,
                date_tag="2026-12-11",
                push=True,
                open_pr=False,
                slack_reporter=disabled_slack,
                llm_client=disabled_llm,
            )
            self.assertEqual(code, 0, f"Expected clean sync, got receipt={json.dumps(receipt, indent=2)}")
            self.assertEqual(receipt["outcome"], "clean_candidate")
            self.assertEqual(receipt["conflict_count"], 0)
            self.assertTrue(receipt["mirror_updated"])

            verify_co = tmp / "verify_co"
            git(tmp, "clone", "--branch", "sync/upstream-2026-12-11", str(rox_bare), str(verify_co))
            merged_lib = (verify_co / "crates" / "rox_auth" / "src" / "lib.rs").read_text(encoding="utf-8")
            self.assertIn("pub struct RoxAuth", merged_lib)
            self.assertIn("pub struct RoxSession", merged_lib)
            self.assertNotIn("MacroSession", merged_lib)
            self.assertTrue((verify_co / "crates" / "rox_auth" / "src" / "rox_account.rs").is_file())
            parents = git(verify_co, "rev-list", "--parents", "-n", "1", "HEAD").split()
            self.assertEqual(len(parents), 3)
            self.assertEqual(parents[2], new_up_sha)

            git(rox_bare, "update-ref", "refs/heads/main", receipt["candidate_sha"])
            code2, receipt2 = execute_sync(
                rox_remote=f"file://{rox_bare}",
                upstream_remote=f"file://{up_bare}",
                target_branch="main",
                mirror_branch="upstream/main",
                report_dir=report_dir,
                date_tag="2026-12-11",
                push=True,
                open_pr=False,
                slack_reporter=disabled_slack,
                llm_client=disabled_llm,
            )
            self.assertEqual(code2, 0)
            self.assertEqual(receipt2["outcome"], "up_to_date")
            self.assertTrue((report_dir / "cache-repo.git" / "HEAD").is_file())

    def test_agent_resolves_overlapping_conflict_automatically(self):
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            up_work = tmp / "up_w"
            up_bare = tmp / "up.git"
            rox_work = tmp / "rox_w"
            rox_bare = tmp / "rox.git"
            up_bare.mkdir()
            rox_bare.mkdir()
            git(up_bare, "init", "--bare", "--initial-branch=main")
            git(rox_bare, "init", "--bare", "--initial-branch=main")
            git(up_bare, "config", "uploadpack.allowFilter", "true")
            git(rox_bare, "config", "uploadpack.allowFilter", "true")

            up_work.mkdir()
            git(up_work, "init", "--initial-branch=main")
            (up_work / "src").mkdir()
            (up_work / "src" / "lib.rs").write_text("pub const MODE: &str = \"v1\";\n", encoding="utf-8")
            git(up_work, "add", "-A")
            git(up_work, "commit", "-m", "init")
            base_sha = git(up_work, "rev-parse", "HEAD")
            git(up_work, "push", str(up_bare), "main:main")

            # Rox modifies the same line
            git(tmp, "clone", str(up_bare), str(rox_work))
            (rox_work / "src" / "lib.rs").write_text("pub const MODE: &str = \"rox-v2\";\n", encoding="utf-8")
            git(rox_work, "add", "-A")
            git(rox_work, "commit", "-m", "feat: rox mode")
            git(rox_work, "push", str(rox_bare), "main:main")
            git(rox_work, "push", str(rox_bare), f"{base_sha}:refs/heads/upstream/main")

            # Upstream also modifies the exact same line -> true 3-way conflict!
            (up_work / "src" / "lib.rs").write_text("pub const MODE: &str = \"v2-fast\";\n", encoding="utf-8")
            git(up_work, "add", "-A")
            git(up_work, "commit", "-m", "perf: fast v2 (#202)")
            git(up_work, "push", str(up_bare), "main:main")

            fake_llm = LLMClient(provider="openai", api_base="https://mock.local", api_key="k", model="m", source="mock")
            with mock.patch.object(
                fake_llm,
                "complete_json",
                return_value={
                    "can_resolve": True,
                    "summary_ru": "объединены режим rox-v2 и оптимизация fast",
                    "resolved_content": 'pub const MODE: &str = "rox-v2-fast";\n',
                },
            ):
                code, receipt = execute_sync(
                    rox_remote=f"file://{rox_bare}",
                    upstream_remote=f"file://{up_bare}",
                    target_branch="main",
                    mirror_branch="upstream/main",
                    report_dir=tmp / "rep",
                    date_tag="2026-12-11",
                    push=True,
                    open_pr=False,
                    slack_reporter=SlackSyncReporter(None, enabled=False),
                    llm_client=fake_llm,
                )
            self.assertEqual(code, 0)
            self.assertEqual(receipt["outcome"], "clean_candidate")
            self.assertTrue(any("Разрешено конфликтов" in a for a in receipt["agent_actions"]))

    def test_russian_two_group_changelog_structure_and_pr_links(self):
        rox_items = [
            ChangeEntry(
                group="rox",
                repo_slug="id-2/0-macro",
                pr_number=9,
                pr_url="https://github.com/id-2/0-macro/pull/9",
                commit_sha="7f9e70c065",
                raw_title="feat(auth): integrate Rox Account sign-in screen",
                surface=classify_product_surface(["crates/platform/auth/rox_auth/src/lib.rs"], "rox_auth"),
            ),
            ChangeEntry(
                group="rox",
                repo_slug="id-2/0-macro",
                pr_number=10,
                pr_url="https://github.com/id-2/0-macro/pull/10",
                commit_sha="1234567890",
                raw_title="feat(verify): add 5-part brand, media asset, and Russian i18n integrity tests",
                surface=classify_product_surface(["tooling/rox_verify/test_rox_integrity.py"], "verify"),
            ),
        ]
        up_items = [
            ChangeEntry(
                group="upstream",
                repo_slug="macro-inc/macro",
                pr_number=4821,
                pr_url="https://github.com/macro-inc/macro/pull/4821",
                commit_sha="8d27174a72",
                raw_title="feat(email): add IMAP folder incremental sync in Macro (#4821)",
                surface=classify_product_surface(["crates/email/email/core/src/lib.rs"], "email"),
            ),
        ]
        disabled_llm = LLMClient(provider="disabled", api_base="", api_key="", model="", source="test")
        translate_entries_to_russian(rox_items + up_items, disabled_llm)
        md, slack_mrkdwn = render_changelog_ru(
            date_tag="2026-12-11",
            version_tag="v2026.12.11-rox",
            rox_entries=rox_items,
            upstream_entries=up_items,
            target_sha="7f9e70c065d07a3d876b29b6fe71d15421e7ab72",
            upstream_sha="8d27174a725df4d697d1ea607f7533f270637d39",
        )
        # Group 1 must strictly precede Group 2
        g1_pos = md.index("## 1. Наши изменения (Rox)")
        g2_pos = md.index("## 2. Синхронизированные обновления из Upstream")
        self.assertLess(g1_pos, g2_pos)
        # Product surfaces present in Russian
        self.assertIn("### Аккаунт, авторизация и безопасность", md)
        self.assertIn("### Почта и календарь", md)
        # Concrete PR links present in both Markdown and Slack mrkdwn
        self.assertIn("[PR #9](https://github.com/id-2/0-macro/pull/9)", md)
        self.assertIn("[PR #4821](https://github.com/macro-inc/macro/pull/4821)", md)
        self.assertIn("<https://github.com/id-2/0-macro/pull/9|PR #9>", slack_mrkdwn)
        self.assertIn("<https://github.com/macro-inc/macro/pull/4821|PR #4821>", slack_mrkdwn)
        # Zero old brand 'Macro' leaked into Russian bullet descriptions
        for item in rox_items + up_items:
            self.assertNotIn("Macro", item.summary_ru)


if __name__ == "__main__":
    unittest.main()
