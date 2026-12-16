"""old_brand fails on the mistake it guards against, in a throwaway tree."""

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
CHECK = ROOT / "checks" / "checks" / "python" / "old_brand.py"

# Assembled at run time so this file does not trip the check itself.
FORMER_NAME = "mac" + "ro_db"


class OldBrand(unittest.TestCase):
    def setUp(self) -> None:
        self.tree = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tree)

        for directory in ("scripts", "docs", "crates"):
            (self.tree / directory).mkdir()

        shutil.copy(ROOT / "scripts" / "check-old-brand.sh", self.tree / "scripts")
        (self.tree / "docs" / "old-brand-allowlist.md").write_text(
            "| Имя | Где | Почему |\n|---|---|---|\n| `unused` | `none` | fixture |\n",
            encoding="utf-8",
        )

    def run_check(self) -> int:
        return subprocess.run([sys.executable, CHECK], cwd=self.tree, capture_output=True).returncode

    def test_clean_tree_passes(self) -> None:
        (self.tree / "crates" / "lib.rs").write_text("use rox_db;\n")

        self.assertEqual(self.run_check(), 0)

    def test_former_name_fails(self) -> None:
        (self.tree / "crates" / "lib.rs").write_text(f"use {FORMER_NAME};\n")

        self.assertEqual(self.run_check(), 1)


if __name__ == "__main__":
    unittest.main()
