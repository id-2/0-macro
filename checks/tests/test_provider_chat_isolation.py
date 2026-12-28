"""provider_chat_isolation fails a change set that adds a document provider and touches chat code."""

import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "checks" / "python"))

import provider_chat_isolation  # noqa: E402

PROVIDER = {"id": "rox.notes", "contributions": [{"kind": "documentProvider", "id": "notes"}]}
PANEL = {"id": "rox.panel", "contributions": [{"kind": "panel", "id": "main"}]}
CHAT = "apps/web/src/features/chat/ChatWithAgentButton.tsx"


def git(*args: str) -> None:
    subprocess.run(
        ["git", "-c", "user.name=test", "-c", "user.email=test@example.invalid", *args],
        check=True,
        stdout=subprocess.DEVNULL,
    )


def write(path: str, content: str) -> None:
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(content)


class ProviderChatIsolation(unittest.TestCase):
    def setUp(self) -> None:
        self.previous = os.getcwd()
        self.directory = tempfile.TemporaryDirectory()
        os.chdir(self.directory.name)
        git("init", "-q")
        write(CHAT, "base\n")
        write("apps/web/src/extensions/rox.old/rox-extension.json", json.dumps(PROVIDER))
        git("add", ".")
        git("commit", "-q", "-m", "base")

    def tearDown(self) -> None:
        os.chdir(self.previous)
        self.directory.cleanup()

    def pull_request(self, files: dict[str, str]) -> None:
        for path, content in files.items():
            write(path, content)
        git("add", "--all")
        git("commit", "-q", "--allow-empty", "-m", "change")

    def run_check(self, **environment: str) -> tuple[int, str]:
        out = io.StringIO()
        environment = {"PATH": os.environ["PATH"], **environment}
        with mock.patch.dict("os.environ", environment, clear=True), contextlib.redirect_stdout(out):
            code = provider_chat_isolation.main()
        return code, out.getvalue()

    def test_new_provider_with_chat_change_fails(self) -> None:
        self.pull_request(
            {
                "apps/web/src/extensions/rox.notes/rox-extension.json": json.dumps(PROVIDER),
                CHAT: "changed\n",
            }
        )
        code, output = self.run_check(PR_BASE="HEAD^1")
        self.assertEqual(code, 1)
        self.assertIn(CHAT, output)
        self.assertIn("rox.notes", output)

    def test_new_provider_with_host_changes_passes(self) -> None:
        self.pull_request(
            {
                "apps/web/src/extensions/rox.notes/rox-extension.json": json.dumps(PROVIDER),
                "apps/web/src/lib/extension-host/manifests.generated.ts": "generated\n",
                "apps/web/src/features/block-code/component/Block.tsx": "host\n",
            }
        )
        self.assertEqual(self.run_check(PR_BASE="HEAD^1"), (0, ""))

    def test_chat_change_without_new_provider_passes(self) -> None:
        self.pull_request(
            {
                "apps/web/src/extensions/rox.old/rox-extension.json": json.dumps({**PROVIDER, "version": "2"}),
                "apps/web/src/extensions/rox.panel/rox-extension.json": json.dumps(PANEL),
                CHAT: "changed\n",
            }
        )
        self.assertEqual(self.run_check(PR_BASE="HEAD^1"), (0, ""))

    def test_without_a_base_passes(self) -> None:
        self.pull_request(
            {
                "apps/web/src/extensions/rox.notes/rox-extension.json": json.dumps(PROVIDER),
                CHAT: "changed\n",
            }
        )
        self.assertEqual(self.run_check(), (0, ""))


if __name__ == "__main__":
    unittest.main()
