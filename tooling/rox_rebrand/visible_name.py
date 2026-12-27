"""The bare product name in text people read: titles, dialogs, translations.

The rest of the engine renames identifiers, domains and packages. The word on
its own needs more care, because it is also data: a saved theme's id, a line in
a calendar event that was already sent, a class in the SDK. This module knows
where the word is only text, and renames it there.

Run as a script it lists what is left, one `file:line` each, and exits 1.
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

# Where every bare name outside a comment is text, unless a pattern below says
# otherwise.
SCOPES: tuple[str, ...] = (
    "apps/web/src/",
    "apps/web/tests/",
    "apps/web/tauri/",
    "packages/lexical-core/",
    # Mail the server sends, and the pages people sign in and allow access on.
    "crates/aws/ses_client/",
    "crates/email/email_formatting/",
    "crates/email/invite_email/",
    "infra/stacks/fusionauth-instance/",
    "services/authentication_service/src/api/email/",
    "services/authentication_service/src/api/merge/",
    "services/authentication_service/src/api/mobile_welcome_email.rs",
    "services/mcp_auth_proxy_service/templates/",
    "services/mcp_auth_proxy_service/src/inbound/",
    # What the agent is told about the product, which it repeats to people.
    "crates/ai/sessions/agent_prompts/",
    "crates/ai/primitives/agent_tools/src/self_knowledge",
    "crates/ai/primitives/agent_tools/src/search_tools",
    "crates/ai/sessions/agent_inmem/inbound/src/rig_engine/unseen",
    # The name of the product's own tools on a card that asks for approval.
    "crates/ai/sessions/agent_egress/core/src/approval.rs",
    "crates/ai/sessions/agent_egress/core/src/service.rs",
    "crates/ai/sessions/agent_inmem/outbound/src/approval_gate.rs",
    "crates/ai/sessions/agent_inmem/outbound/src/approval_gate/bots.rs",
    # Errors a booking page and an event draft show as they are.
    "crates/ai/code_mode/agent_code_mode/core/src/reviews/drafts.rs",
    "crates/calendar/calendar_scheduling/core/src/models.rs",
    # The line a call adds to a calendar event.
    "crates/calendar/calendar_events/core/src/meeting_links",
    "crates/calendar/calendar_events/core/src/mutations/test/copy.rs",
    "crates/calendar/calendar_events/inbound/src/toolset/test.rs",
    "crates/testing/email_e2e/tests/calendar_shares.rs",
    # The public site and the documentation it shows.
    "apps/marketing/index.html",
    "apps/marketing/start.html",
    "apps/marketing/public/",
    "apps/marketing/scripts/",
    "apps/marketing/src/",
    "apps/docs/",
)
EXTENSIONS: frozenset[str] = frozenset({
    ".ts", ".tsx", ".js", ".html", ".kt", ".swift", ".xml", ".plist", ".yml", ".rs", ".md",
    ".mdx", ".svg", ".vtt",
})
# Notes for developers, not text people of the product read.
DEVELOPER_DOCS: frozenset[str] = frozenset({"AGENTS.md", "CLAUDE.md", "README.md"})
# `apps/docs/changelog/` quotes the titles of pull requests in the project Rox
# started from.
SKIPPED_PARTS: tuple[str, ...] = (
    "apps/docs/changelog/", "/generated/", "/node_modules/", "/testdata/", "/fixtures/", "/xlsx-fixtures/")

# Files that must read the name older versions wrote.
READS_OLDER_TEXT: frozenset[str] = frozenset({
    "apps/web/src/features/calendar/utils/macro-call-link.ts",
    "apps/web/src/features/calendar/utils/macro-call-link.test.ts",
    "apps/web/src/features/video-tutorials/core/support-channel.ts",
    "apps/web/src/features/video-tutorials/BlockTutorial.test.tsx",
    # Its people and projects are found by typing "macro".
    "apps/web/src/features/command/rank-command-search-items.test.ts",
})

# ASCII classes on purpose: in Japanese the next letter follows without a space.
# `Macro(`, `Macro<T>` and `Macro.x` are the SDK's class and `X::Macro` is an
# enum's variant; `Macro</b>` is text.
NAME_RE = re.compile(
    r"(?<![A-Za-z0-9_/.$-])(?<!::)Macro(?![A-Za-z0-9_-]|\(|<(?=[A-Z])|\.[A-Za-z_]|,? Inc\b)"
)
# A file that uses the SDK's class: there the word is code in too many shapes
# (`{ Macro }`, `: Macro`) to tell it from text.
SDK_CLASS_RE = re.compile(r"\bimport\b[^;'\"]*\bMacro\b[^;'\"]*from ['\"]@[\w-]+/sdk")
# In Markdown and in Rust's raw strings a line starting with `#` is a heading.
COMMENT_LINE_RE = re.compile(r"^\s*(?://|/\*|\*(?!\*)|\{/\*|<!--)")
YAML_COMMENT_RE = re.compile(r"^\s*#")
# Saved values: the ids of themes, a folder in the home directory, and the name
# support channels had.
SAVED_VALUE_RE = re.compile(
    r"""(?<!name: ['"])Macro (?:Light\b|Dark\b|\$\{mode )|join\("Macro"\)|Macro Support x |(?<=LABEL: &str = ")Join Macro call|PRODID:-//Macro//|\bid: 'Macro'|DefaultTheme = 'Macro'|applyTheme\('Macro'|themeId = 'Macro'"""
)
THEME_NAME_RE = re.compile(r"(\bname: ')Macro(-Gruvbox')")

# The agent program on a person's computer is built as `roxd`, so every command
# line, path to the executable and sentence about it has to say so. Its config
# folder, service, log and release file names stay `macrod`: installed copies
# look for them.
PROGRAM_SCOPES: tuple[str, ...] = (
    "crates/ai/roxd/",
    "apps/web/scripts/",
    "apps/web/src/",
    "apps/web/tauri/",
    "docs/agent-guide/",
    "nix/",
    "tooling/xtask/crates/xtask_workflows/src/",
    ".github/workflows/",
)
PROGRAM_RE = re.compile(
    r"macrod(?=\.exe\b)"
    r"|(?<=binaries/)macrod\b|(?<=\}/bin/)macrod\b"
    r"|(?<=\$install_dir/)macrod\b"
    r"|(?<![\w./\\~$%{}<@:-])macrod(?= --[a-z]"
    r"| (?:detect-agents|enroll|herdr-acp|herdr-pane|inspect|mcp|pair|profiles|service-unit|service|setup-mcp)\b(?!-))"
    r"|(?<=[Rr]un `)macrod(?=`)|(?<=start `)macrod(?=`)"
    r"|(?<=\")macrod(?=: )"
    r"|\bmacrod(?= (?:is paired but|auto-started|config at|runs in a herdr|runs without telemetry"
    r"|is running, but|is already running|is running with|stopped; this|exited with an error))"
)


def rename_program(rel: str, text: str) -> str:
    if "macrod" not in text or not rel.startswith(PROGRAM_SCOPES):
        return text
    if any(part in rel for part in SKIPPED_PARTS):
        return text
    return PROGRAM_RE.sub("roxd", text)


def in_scope(rel: str) -> bool:
    return (
        rel.startswith(SCOPES)
        and Path(rel).suffix.lower() in EXTENSIONS
        and Path(rel).name not in DEVELOPER_DOCS
        and rel not in READS_OLDER_TEXT
        and not any(part in rel for part in SKIPPED_PARTS)
    )


def _is_comment(line: str, suffix: str) -> bool:
    if suffix == ".yml":
        return YAML_COMMENT_RE.match(line) is not None
    return suffix != ".md" and COMMENT_LINE_RE.match(line) is not None


def _rename_line(line: str, suffix: str) -> str:
    if "Macro" not in line or _is_comment(line, suffix):
        return line
    line = THEME_NAME_RE.sub(r"\1Rox\2", line)
    kept = [m.span() for m in SAVED_VALUE_RE.finditer(line)]
    return NAME_RE.sub(
        lambda m: m.group(0) if any(a <= m.start() < b for a, b in kept) else "Rox",
        line,
    )


def rename_visible_name(rel: str, text: str) -> str:
    text = rename_program(rel, text)
    if "Macro" not in text or not in_scope(rel) or SDK_CLASS_RE.search(text):
        return text
    suffix = Path(rel).suffix.lower()
    return "\n".join(_rename_line(line, suffix) for line in text.split("\n"))


def leftovers(root: Path) -> list[str]:
    scopes = dict.fromkeys(SCOPES + PROGRAM_SCOPES)
    files = subprocess.run(
        ["git", "-C", str(root), "ls-files", "-z", "--", *(f"{scope}*" for scope in scopes)],
        capture_output=True, text=True, check=True,
    ).stdout.split("\0")
    found: list[str] = []
    for rel in filter(None, files):
        path = root / rel
        if path.is_symlink() or not path.is_file():
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        found += [
            f"{rel}:{number}: {line.strip()[:120]}"
            for number, line in enumerate(text.split("\n"), 1)
            if rename_program(rel, line) != line
        ]
        if not in_scope(rel) or SDK_CLASS_RE.search(text):
            continue
        found += [
            f"{rel}:{number}: {line.strip()[:120]}"
            for number, line in enumerate(text.split("\n"), 1)
            if _rename_line(line, path.suffix.lower()) != line
        ]
    return found


if __name__ == "__main__":
    remaining = leftovers(Path(__file__).resolve().parents[2])
    print("\n".join(remaining))
    sys.exit(1 if remaining else 0)
