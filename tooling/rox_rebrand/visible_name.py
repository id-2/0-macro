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
    "crates/ai/teammates/agent_egress/core/src/approval.rs",
    "crates/ai/teammates/agent_egress/core/src/service.rs",
    "crates/ai/sessions/agent_inmem/outbound/src/approval_gate.rs",
    "crates/ai/sessions/agent_inmem/outbound/src/approval_gate/bots.rs",
    # Errors a booking page and an event draft show as they are.
    "crates/ai/code_mode/agent_code_mode/core/src/reviews/drafts.rs",
    "crates/calendar/calendar_scheduling/core/src/models.rs",
    # Refusals about a person's computers, shown as they are.
    "crates/ai/cloud_agents/harnesses/core/src/ports.rs",
    "crates/ai/cloud_agents/harnesses/inbound/src/axum_router",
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
# Programs whose answers, prompts and errors reach people, in files that are
# mostly code. Only the word inside a string literal is text there.
SOURCE_SCOPES: tuple[str, ...] = (
    "crates/",
    "services/",
    "packages/collaboration/src/",
    "packages/muppet/",
    "packages/spreadsheet/src/",
    "packages/teammate/behavior/",
)
SOURCE_EXTENSIONS: frozenset[str] = frozenset({".rs", ".ts"})
SOURCE_SKIPPED: tuple[str, ...] = (
    "crates/rox_db/",
    "crates/testing/",
    "crates/comms/whatsapp/whatsmeow",
    # Internal bots of the team that builds the product, and its legal text.
    "services/bots_service/",
    "services/cla_service/",
    "services/coding_agent_service/",
    # These must know the older name.
    "crates/comms/mention_utils/",
    # Descriptions generated from doc comments, and the API's own names.
    "crates/types/ids/",
    "crates/ai/code_mode/code_execution/core/src/operations/test.rs",
    "services/document_storage_service/src/api/documents/initialize_starter_docs.rs",
    "services/mcp_auth_proxy_service/src/domain/client_name",
    # Text of the SDK's own guides.
    "crates/ai/code_mode/agent_code_mode/core/src/documentation/test.rs",
    # An organization on GitHub.
    "crates/integrations/github_pull_requests/core/src/models/changes/test.rs",
    # The compiler of the SDK's language: `Macro` there is the class's name.
    "crates/ai/code_mode/agent_language/",
    # These check that the older name is gone, or that it is still recognised.
    "services/document_storage_service/src/rpc/starter_docs/test.rs",
    "crates/calendar/calendar_events/core/src/ics/test.rs",
    "crates/ai/folds/agent_fold/core/src/test/harness.rs",
    # Variants of an enum printed by name.
    "crates/ai/folds/agent_fold/cli/src/bin/fold_jsonl/",
    # Titles of pages on the web that the tests read.
    "crates/integrations/unfurl/core/src/url_parsers.rs",
    "services/unfurl_service/src/unfurl.rs",
)
SOURCE_SKIPPED_PARTS: tuple[str, ...] = (
    "/bench/", "/examples/", "/scripts/", "/eval/", "/fixtures/", "/testdata/", "/generated/",
)
EXTENSIONS: frozenset[str] = frozenset({
    ".ts", ".tsx", ".js", ".html", ".kt", ".swift", ".xml", ".plist", ".yml", ".rs", ".md",
    ".mdx", ".svg", ".vtt",
})
# Notes for developers, not text people of the product read.
DEVELOPER_DOCS: frozenset[str] = frozenset({"AGENTS.md", "CLAUDE.md", "DESIGN.md", "README.md"})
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


# In a string literal of a program. The SDK's class in code written for it, a
# metrics namespace, a rule and a folder looked up by name in a mailbox, text in
# saved test documents, and SQL, whose text is the key of the query cache.
SOURCE_KEPT_RE = re.compile(
    r"""\{[^{}\n]*\bMacro\b[^{}\n]*\}\s*from\b|[:<]\s*(?:typeof\s+)?Macro\s*[;,)=}\[>]|<Macro\[|"""
    r"""\bMacro/(?=[A-Z])|\bMacro block |\bMacro Archive\b|\bMacro Support\b|"""
    r"""\bMacro API error\b|\b(?:type|name) 'Macro\b|\binstanceof Macro\b|\bMacro comes from the SDK\b|"""
    r"""\bEdited in Macro: |\bparagraph added in Macro\b|"""
    # The class imported or declared in text, and the title starter documents had,
    # which their ids are made from.
    r"""`Macro` client\b|\bimport ?\{ ?Macro ?\}|\btype Macro =|\bMacro how to guide\b"""
)
SQL_RE = re.compile(r"\b(?:SELECT\b[\s\S]*\bFROM|INSERT INTO|UPDATE\b[\s\S]*\bSET|DELETE FROM)\b|^\s*--", re.MULTILINE)
# What the API reference says about a status or a group of endpoints.
API_REFERENCE_RE = re.compile(r"\(\s*(?:status|name) = [^\n]*$")
RUST_TOKEN_RE = re.compile(
    r"""//[^\n]*|/\*[\s\S]*?\*/|\bb?r(#*)"[\s\S]*?"\1|b?"(?:\\[\s\S]|[^"\\])*"|b?'(?:\\[^\n]+?|[^'\\\n])'"""
)
# A regular expression literal starts where a value may.
TS_TOKEN_RE = re.compile(
    r"""//[^\n]*|/\*[\s\S]*?\*/|'(?:\\[\s\S]|[^'\\\n])*'|"(?:\\[\s\S]|[^"\\\n])*"|"""
    r"""`(?:\\[\s\S]|\$\{(?:[^{}`]|\{[^{}]*\}|`(?:\\[\s\S]|[^`\\])*`)*\}|[^`\\])*`|"""
    r"""(?<=[(,=:\[!&|?{};\n])[ \t]*/(?![/*])(?:\\.|\[(?:\\.|[^\]\\\n])*\]|[^/\\\n])+/"""
)


def in_scope(rel: str) -> bool:
    return (
        rel.startswith(SCOPES)
        and Path(rel).suffix.lower() in EXTENSIONS
        and Path(rel).name not in DEVELOPER_DOCS
        and rel not in READS_OLDER_TEXT
        and not any(part in rel for part in SKIPPED_PARTS)
    )


# Prompts and guides that programs load from files of prose. A file named in
# capitals there is a document for developers, apart from these.
SOURCE_PROSE_FILES: tuple[str, ...] = (
    "crates/ai/code_mode/agent_code_mode/SKILL.md",
    "crates/ai/sessions/agent_harness/container/SYSTEM.md",
    "crates/engines/pptx/pptx_engine/src/blank/app.xml",
    "packages/teammate/PROMPTS.md",
    "services/ai_editing_service/src/ai-editing/prompts/API_COMPLETE.md",
)


def in_source_prose(rel: str) -> bool:
    if rel in SOURCE_PROSE_FILES:
        return True
    return (
        rel.startswith(SOURCE_SCOPES)
        and not rel.startswith(SOURCE_SKIPPED)
        and not any(part in rel for part in SOURCE_SKIPPED_PARTS)
        and ("/src/" in rel or rel.startswith("packages/teammate/behavior/"))
        and (
            (rel.endswith(".md") and not Path(rel).stem.isupper())
            or (rel.endswith(".test.ts.snap") and rel.startswith("packages/teammate/behavior/"))
        )
    )


def in_source_scope(rel: str) -> bool:
    return (
        rel.startswith(SOURCE_SCOPES)
        and Path(rel).suffix.lower() in SOURCE_EXTENSIONS
        and not rel.startswith(SOURCE_SKIPPED)
        and rel not in READS_OLDER_TEXT
        and not any(part in rel for part in SOURCE_SKIPPED_PARTS)
    )


def _rename_outside_kept(text: str) -> str:
    kept = [m.span() for regex in (SOURCE_KEPT_RE, SAVED_VALUE_RE) for m in regex.finditer(text)]
    return NAME_RE.sub(
        lambda m: m.group(0) if any(a <= m.start() < b for a, b in kept) else "Rox",
        text,
    )


def _rename_literals(text: str, suffix: str) -> str:
    def rename(match: re.Match[str]) -> str:
        token = match.group(0)
        if "Macro" not in token or token.startswith(("//", "/*")) or SQL_RE.search(token):
            return token
        if suffix == ".rs" and API_REFERENCE_RE.search(text[text.rfind("\n", 0, match.start()) + 1:match.start()]):
            return token
        return _rename_outside_kept(token)

    return (RUST_TOKEN_RE if suffix == ".rs" else TS_TOKEN_RE).sub(rename, text)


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
    if "Macro" not in text:
        return text
    suffix = Path(rel).suffix.lower()
    if not in_scope(rel):
        if in_source_prose(rel):
            return _rename_outside_kept(text)
        return _rename_literals(text, suffix) if in_source_scope(rel) else text
    if SDK_CLASS_RE.search(text):
        return text
    return "\n".join(_rename_line(line, suffix) for line in text.split("\n"))


def leftovers(root: Path) -> list[str]:
    files = subprocess.run(
        ["git", "-C", str(root), "grep", "-lzw", "Macro", "--", *(f"{scope}*" for scope in (*SCOPES, *SOURCE_SCOPES, *SOURCE_PROSE_FILES))],
        capture_output=True, text=True,
    ).stdout.split("\0")
    found: list[str] = []
    programs = subprocess.run(
        ["git", "-C", str(root), "grep", "-lzw", "macrod", "--", *(f"{scope}*" for scope in PROGRAM_SCOPES)],
        capture_output=True, text=True,
    ).stdout.split("\0")
    for rel in sorted({*files, *programs} - {""}):
        if not (in_scope(rel) or in_source_scope(rel) or in_source_prose(rel) or rel in programs):
            continue
        path = root / rel
        if path.is_symlink() or not path.is_file():
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        lines = zip(text.split("\n"), rename_visible_name(rel, text).split("\n"), strict=True)
        found += [
            f"{rel}:{number}: {line.strip()[:120]}"
            for number, (line, renamed) in enumerate(lines, 1)
            if renamed != line
        ]
    return found


if __name__ == "__main__":
    remaining = leftovers(Path(__file__).resolve().parents[2])
    print("\n".join(remaining))
    sys.exit(1 if remaining else 0)
