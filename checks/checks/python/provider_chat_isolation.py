"""A pull request that adds a document provider leaves shared chat code alone.

A new editor plugs in as an extension package whose `rox-extension.json`
declares a `documentProvider`; the host opens its file types from Drive, chat
cards and splits. Adding one must not need changes to the chat itself, so a
change set that adds such a manifest under `apps/web/src/extensions/` fails
when it also changes a file under SHARED_CHAT_PATHS. Changes to the extension
host, blocks and generated tables are allowed: they are how a provider is
reached, not the chat.

CI's repository checks set PR_BASE, the commit the PR's changes are diffed
against (`git diff PR_BASE HEAD`). Without PR_BASE (locally, or under
`checks/run.py` outside a pull request) there is nothing to compare, so it
passes. To check a branch by hand:
`PR_BASE=origin/main python3 checks/checks/python/provider_chat_isolation.py`.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

EXTENSIONS = "apps/web/src/extensions/"

# Shared chat code: the chat and agent conversation UI, the chat card host and
# the agent backend.
SHARED_CHAT_PATHS = (
    "apps/web/src/features/chat/",
    "apps/web/src/features/block-chat/",
    "apps/web/src/features/block-agent/",
    "apps/web/src/features/agent-cards/",
    "apps/web/src/features/agent-conversations/",
    "apps/web/src/features/agent-navigation/",
    "apps/web/src/lib/core/component/AI/",
    "apps/web/src/lib/extension-host/views/extension-chat-card.tsx",
    "crates/ai/",
)


def diff(base: str, *filters: str) -> list[str]:
    """Paths changed since `base`, NUL-separated so any name stays one path."""
    result = subprocess.run(
        ["git", "diff", "-z", "--name-only", "--no-renames", *filters, base, "HEAD"],
        check=True,
        stdout=subprocess.PIPE,
        text=True,
    )
    return [path for path in result.stdout.split("\0") if path]


def declares_provider(manifest: str) -> bool:
    try:
        data = json.loads(Path(manifest).read_text())
    except (OSError, ValueError):
        return False
    return any(
        isinstance(c, dict) and c.get("kind") == "documentProvider"
        for c in data.get("contributions") or []
    )


def main() -> int:
    base = os.environ.get("PR_BASE", "").strip()
    if not base:
        return 0
    added = [
        path
        for path in diff(base, "--diff-filter=A")
        if path.startswith(EXTENSIONS) and path.endswith("/rox-extension.json") and declares_provider(path)
    ]
    if not added:
        return 0
    chat = [path for path in diff(base) if path.startswith(SHARED_CHAT_PATHS)]
    if not chat:
        return 0
    print(f"{', '.join(added)} adds a document provider, so shared chat code must not change:")
    for path in chat:
        print(f"  {path}")
    return 1


if __name__ == "__main__":
    sys.exit(main())
