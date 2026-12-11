import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
REBRAND_DIR = HERE.parent / "rox_rebrand"
for p in (HERE, REBRAND_DIR):
    if str(p) not in sys.path:
        sys.path.insert(0, str(p))

from apply import run_engine  # noqa: E402
from daily_sync import execute_sync  # noqa: E402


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
        """Prove that when upstream edits `crates/macro_auth/src/lib.rs` using `MacroAuth`
        while Rox has already deep-rebranded `crates/rox_auth/src/lib.rs` to `RoxAuth` AND
        added its own `rox_feature.rs`, `daily_sync.py` merges cleanly with ZERO conflicts!"""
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

            # 1. Create base commit in upstream (`crates/macro_auth/src/lib.rs`)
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
            git(up_work, "commit", "-m", "feat: initial upstream")
            base_sha = git(up_work, "rev-parse", "HEAD")
            git(up_work, "push", str(up_bare), "main:main")

            # 2. Fork to Rox, apply deep rebrand (`crates/rox_auth`, `RoxAuth`) + add Rox feature
            git(tmp, "clone", str(up_bare), str(rox_work))
            run_engine(rox_work, check_only=False)
            (rox_work / "crates" / "rox_auth" / "src" / "rox_account.rs").write_text(
                "pub fn rox_only_feature() -> &'static str { \"rox\" }\n", encoding="utf-8"
            )
            git(rox_work, "add", "-A")
            git(rox_work, "commit", "-m", "feat(rox): deep rebrand and rox_account")
            git(rox_work, "push", str(rox_bare), "main:main")
            git(rox_work, "push", str(rox_bare), f"{base_sha}:refs/heads/upstream/main")

            # 3. Upstream advances `crates/macro_auth/src/lib.rs` using `MacroAuth` and `MacroSession`!
            (up_work / "crates" / "macro_auth" / "src" / "lib.rs").write_text(
                "pub struct MacroAuth {\n    pub version: u32,\n}\n"
                "pub struct MacroSession {\n    pub active: bool,\n}\n",
                encoding="utf-8",
            )
            git(up_work, "add", "-A")
            git(up_work, "commit", "-m", "feat(auth): add MacroSession in upstream")
            new_up_sha = git(up_work, "rev-parse", "HEAD")
            git(up_work, "push", str(up_bare), "main:main")

            # 4. Run 24h sync pipeline with --push!
            report_dir = tmp / "reports"
            code, receipt = execute_sync(
                rox_remote=str(rox_bare),
                upstream_remote=str(up_bare),
                target_branch="main",
                mirror_branch="upstream/main",
                report_dir=report_dir,
                date_tag="2026-12-11",
                push=True,
                open_pr=False,
            )
            self.assertEqual(code, 0, f"Expected clean sync, got receipt={json.dumps(receipt, indent=2)}")
            self.assertEqual(receipt["outcome"], "clean_candidate")
            self.assertEqual(receipt["conflict_count"], 0)
            self.assertTrue(receipt["mirror_updated"])

            # 5. Inspect resulting `sync/upstream-2026-12-11` branch in rox_bare:
            #    - `MacroSession` was automatically translated to `RoxSession` in `crates/rox_auth/src/lib.rs`!
            #    - `rox_account.rs` is preserved!
            #    - `new_up_sha` is second parent of candidate commit!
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


if __name__ == "__main__":
    unittest.main()
