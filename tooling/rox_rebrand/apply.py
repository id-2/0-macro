#!/usr/bin/env python3
"""Deterministic, idempotent Rox deep-rebrand and downstream patch runner.

Modes:
  python3 tooling/rox_rebrand/apply.py [--root DIR]          # apply in place
  python3 tooling/rox_rebrand/apply.py [--root DIR] --check  # exit 1 if any change needed
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tomllib

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from rules import (  # noqa: E402
    EXPLICIT_FILE_RENAMES,
    FORBIDDEN_THIRD_PARTY_TRACKER_IDS,
    IDENTIFIER_TOKEN_RE,
    LEGACY_PURGE_PATHS,
    NPM_EXACT_RENAMES,
    NPM_SCOPE_FROM,
    NPM_SCOPE_TO,
    PRESERVED_IDENTIFIERS,
    PROTECTED_PATH_PREFIXES,
    RENAMED_CRATE_BASES,
    SKIP_DIRS,
    UPSTREAM_DEPLOY_CALLERS,
    UPSTREAM_REUSABLE_DEPLOYS,
    UPSTREAM_WORKFLOWS_DISABLE_AUTO_TRIGGERS,
    map_crate_name,
    transform_identifier_token,
)

TEXT_EXTENSIONS: frozenset[str] = frozenset({
    ".rs", ".sql", ".graphql", ".gql",
    ".ts", ".tsx", ".js", ".mjs", ".cjs", ".jsx",
    ".toml", ".json", ".jsonc", ".yml", ".yaml",
    ".sh", ".just", ".nix", ".py", ".go",
    ".html", ".css", ".md", ".mdx", ".xml", ".plist", ".entitlements", ".kt", ".swift",
    ".nsh", ".cfg", ".svg",
})

DOMAIN_ONLY_EXTENSIONS: frozenset[str] = frozenset({
    ".snap", ".sse", ".jsonl",
})

TEXT_FILENAMES: frozenset[str] = frozenset({
    "justfile", "Dockerfile", "Caddyfile", "CODEOWNERS", "Cargo.lock",
})

# File-basename replacements in code/UI directories (excluding migrations & fixtures).
BASENAME_SUBS: tuple[tuple[str, str], ...] = (
    ("MacroLogo", "RoxLogo"),
    ("MacroMark", "RoxMark"),
    ("MacroHero", "RoxHero"),
    ("MacroToolCall", "RoxToolCall"),
    ("MacroComputers", "RoxComputers"),
    ("hideIncompleteMacroXml", "hideIncompleteRoxXml"),
    ("in-macro-section", "in-rox-section"),
    ("macro-mark-icon", "rox-mark-icon"),
    ("macro-comments", "rox-comments"),
    ("macroAppUrl", "roxAppUrl"),
    ("macro-light", "rox-light"),
    ("macro-dark", "rox-dark"),
    ("macro-gruvbox", "rox-gruvbox"),
    ("MacroVsLinear", "RoxVsLinear"),
    ("MacroVsNotion", "RoxVsNotion"),
    ("ic_macro_notification", "ic_rox_notification"),
    ("Macro.icns", "Rox.icns"),
    ("macrodb", "roxdb"),
    ("MacroMcpSetupModal", "RoxMcpSetupModal"),
    ("macroId", "roxId"),
    ("macroUserIdStr", "roxUserIdStr"),
    ("migrate_macro_db", "migrate_rox_db"),
    ("check_macro_db_migrations", "check_rox_db_migrations"),
)

# Relative import/path reference updates paired with BASENAME_SUBS and file moves.
IMPORT_STRING_SUBS: tuple[tuple[str, str], ...] = (
    ("MacroLogo", "RoxLogo"),
    ("MacroMark", "RoxMark"),
    ("MacroHero", "RoxHero"),
    ("MacroToolCall", "RoxToolCall"),
    ("MacroComputers", "RoxComputers"),
    ("hideIncompleteMacroXml", "hideIncompleteRoxXml"),
    ("in-macro-section", "in-rox-section"),
    ("macro-mark-icon", "rox-mark-icon"),
    ("macro-comments", "rox-comments"),
    ("macroAppUrl", "roxAppUrl"),
    ("macro-light", "rox-light"),
    ("macro-dark", "rox-dark"),
    ("macro-gruvbox", "rox-gruvbox"),
    ("MacroVsLinear", "RoxVsLinear"),
    ("MacroVsNotion", "RoxVsNotion"),
    ("ic_macro_notification", "ic_rox_notification"),
    ("Macro.icns", "Rox.icns"),
    ("Macro.icon", "Rox.icon"),
    ("macro_bundle_updater_plugin", "rox_bundle_updater_plugin"),
    ("crates/macro_db/", "crates/rox_db/"),
    ("/app/macro-favicon.svg", "/app/rox-mark.png"),
    ("/macro-favicon.svg", "/rox-mark.png"),
    ("public/macro-favicon.svg", "public/rox-mark.png"),
    ("/app/macro-email-logo.png", "/app/rox-mark.png"),
    ("macro-email-logo.png", "rox-mark.png"),
    ("/app/macro-email-icon.png", "/app/rox-mark.png"),
    ("macro-email-icon.png", "rox-mark.png"),
    ('https://macro.com/app/rox-mark.png', 'https://rox.one/app/rox-mark.png'),
    ('alt="Macro"', 'alt="Rox"'),
    ("colleague_joined_macro.html", "colleague_joined_rox.html"),
    ("colleague_joined_macro", "colleague_joined_rox"),
)

ICON_DIR_REL = "apps/web/src/components/icon"

# Regexes for contextual `macro_user_id` crate vs struct/SQL column disambiguation.
PG_CAST_TYPES = r"(?:text|varchar|char|bpchar|uuid|json|jsonb|int[248]?|bigint|smallint|boolean|bool|timestamptz|timestamp|bytea|numeric|float[48]?)"
RUST_CRATE_USE_RE = re.compile(
    r"(?<![.\w])(" + "|".join(re.escape(c) for c in sorted(RENAMED_CRATE_BASES, key=len, reverse=True)) + rf")(?=::(?!{PG_CAST_TYPES}\b))"
)
RUST_DB_SUBMOD_PATH_RE = re.compile(
    r"::(macro_user|macro_user_links|macro_user_email_verification|macro_user_info|macro_user_voice)(?=::)"
)
RUST_DB_SUBMOD_USE_RE = re.compile(
    r"\b(use\s+(?:[\w]+::)+(?:\{[^{}]*\b)?)(macro_user|macro_user_links|macro_user_email_verification|macro_user_info|macro_user_voice)\b"
)
RUST_EXTERN_CRATE_RE = re.compile(
    r"\b(extern\s+crate\s+)(" + "|".join(re.escape(c) for c in sorted(RENAMED_CRATE_BASES, key=len, reverse=True)) + r")\b"
)
RUST_MOD_DECL_RE = re.compile(r"\b(mod\s+)(macro_[a-z0-9_]+|macrod|[a-z0-9_]*_macro_[a-z0-9_]*)\b")
RUST_SUBMOD_USE_INFIX_RE = re.compile(
    r"\b(use\s+(?:super|crate|self)(?:::[a-z0-9_]+)*::)([a-z0-9_]*_macro_[a-z0-9_]*)(?=::)"
)
RUST_NONMIGRATION_SQL_PATH_RE = re.compile(
    r'(")((?:[A-Za-z0-9_.-]+/)*[A-Za-z0-9_]*(?:_macro_|_macro\.|_macrotation_|_macrod_)[A-Za-z0-9_.]*\.sql)(")'
)
CLI_PKG_FLAG_RE = re.compile(
    r"((?:-p|--package)\s+[\"']?)("
    + "|".join(re.escape(c) for c in sorted(RENAMED_CRATE_BASES | {"macro-desktop-cef"}, key=len, reverse=True))
    + r")([\"']?)(?![\w-])"
)
QUOTED_CRATE_NAME_RE = re.compile(
    r'(")('
    + "|".join(re.escape(c) for c in sorted(RENAMED_CRATE_BASES | {"macro-desktop-cef"}, key=len, reverse=True))
    + r')(")'
)
CRATE_DIR_PATH_RE = re.compile(
    r"(?<=[/\"'\s])(crates/(?:[a-z0-9_]+/)*)(macro_[a-z0-9_]+|macrod)(?=[/\"'\s,\]\)])"
)
REL_CRATE_PATH_RE = re.compile(
    r'(\.\./)(macro_[a-z0-9_]+|macrod)(?=[/"\'])'
)
HTML_TITLE_RE = re.compile(r"(<title(?:\s[^>]*)?>)(.*?)(</title\s*>)", re.IGNORECASE | re.DOTALL)
STANDALONE_MACRO_WORD_RE = re.compile(r"(?<![A-Za-z0-9_])Macro(?![A-Za-z0-9_])")
LEGACY_MACRO_DOMAIN_RE = re.compile(r"(?:(?<=%40)|(?<![A-Za-z0-9_]))macro\.com(?![A-Za-z0-9_-])", re.IGNORECASE)


def _replace_macro_com_match(match: re.Match[str]) -> str:
    raw = match.group(0)
    if raw.isupper():
        return "ROX.ONE"
    if raw[0].isupper():
        return "Rox.one"
    return "rox.one"


def should_preserve_legacy_macro_com(rel: str) -> bool:
    """Keep historical snapshots, forward-migration data rewrites, PII safe lists, and negative host tests."""
    if is_sql_migration_rel(rel):
        return True
    if rel.startswith("apps/docs/changelog/"):
        return True
    if rel.startswith("docs/") and not rel.startswith("docs/agent-guide/") and rel != "docs/development/running-locally.md":
        return True
    if rel.startswith("apps/marketing/seo/"):
        return True
    if rel == "apps/marketing/src/app/utils/metaHost.test.ts":
        return True
    if rel.startswith("tooling/pii/"):
        return True
    return False


def is_sql_migration_rel(rel: str) -> bool:
    return (
        "/src/migrations/" not in f"/{rel}"
        and ("/migrations/" in f"/{rel}" or "/.migrations/" in f"/{rel}")
    )


def is_protected_rel(rel: str) -> bool:
    if rel.startswith(".sqlx/"):
        return True
    return any(rel == p or rel.startswith(p) for p in PROTECTED_PATH_PREFIXES)


def is_fixture_or_snapshot(rel: str) -> bool:
    return (
        rel.endswith((".xlsm", ".xlsx", ".woff2", ".ttf", ".png", ".jpg", ".jpeg", ".webp", ".mp4", ".gif", ".icns"))
        or "/xlsx-fixtures/" in rel
    )


def merge_move_dir(src: Path, dst: Path) -> None:
    if not dst.exists():
        dst.parent.mkdir(parents=True, exist_ok=True)
        src.rename(dst)
        return
    for child in list(src.iterdir()):
        target = dst / child.name
        if child.is_dir() and not child.is_symlink():
            merge_move_dir(child, target)
        else:
            target.parent.mkdir(parents=True, exist_ok=True)
            if target.exists() or target.is_symlink():
                target.unlink()
            child.rename(target)
    try:
        src.rmdir()
    except OSError:
        shutil.rmtree(src)


def compute_new_filename(rel: str, name: str) -> str:
    if is_protected_rel(rel) or is_fixture_or_snapshot(rel):
        return name
    if is_sql_migration_rel(rel) and name.endswith(".sql"):
        new_name = name
        while "_macro_" in new_name:
            new_name = new_name.replace("_macro_", "_rox_")
        new_name = (
            new_name.replace("_macro.", "_rox.")
            .replace("_macrotation_", "_roxtation_")
            .replace("_macrod_", "_roxd_")
        )
        return new_name
    for old_sub, new_sub in BASENAME_SUBS:
        if old_sub in name:
            return name.replace(old_sub, new_sub)
    if rel.startswith(ICON_DIR_REL + "/") and name.startswith("macro") and name.endswith(".svg"):
        return "rox" + name[5:]
    # Enforce check-old-brand.sh scan_names & module path consistency
    if rel.startswith((
        "crates/",
        "services/",
        "apps/web/src/",
        "apps/web/tauri/",
        "packages/",
        "infra/packages/",
    )):
        if name == "macrod.rs":
            return "roxd.rs"
        if name.startswith("macro_"):
            return "rox_" + name[6:]
        if "_macro_" in name:
            return name.replace("_macro_", "_rox_")
    return name


def rename_paths(root: Path, check_only: bool) -> list[tuple[str, str]]:
    """Rename macro_* crate directories and file names. Returns [(old_rel, new_rel)]."""
    moves: list[tuple[str, str]] = []

    # 1. Explicit file/dir moves (e.g. Macro.icon, Macro.icns, ic_macro_notification.xml, Android MainActivity)
    explicit_dirs = [
        ("apps/web/tauri/macro_bundle_updater_plugin", "apps/web/tauri/rox_bundle_updater_plugin"),
        ("apps/web/tauri/src-tauri/icons/macos/Macro.icon", "apps/web/tauri/src-tauri/icons/macos/Rox.icon"),
        (
            "apps/web/tauri/src-tauri/gen/android/app/src/main/java/com/macro/workspace",
            "apps/web/tauri/src-tauri/gen/android/app/src/main/java/com/rox/one",
        ),
        ("groma/systems/macro/containers/macro-web", "groma/systems/macro/containers/rox-web"),
        ("groma/systems/macro", "groma/systems/rox"),
        (
            "tooling/xtask/crates/xtask_workflows/src/workflows/composite/check_macro_db_migrations",
            "tooling/xtask/crates/xtask_workflows/src/workflows/composite/check_rox_db_migrations",
        ),
    ]
    for old_rel, new_rel in explicit_dirs:
        src = root / old_rel
        if src.exists():
            moves.append((old_rel, new_rel))
            if not check_only:
                merge_move_dir(src, root / new_rel)

    for old_rel, new_rel in EXPLICIT_FILE_RENAMES.items():
        src = root / old_rel
        if src.exists():
            moves.append((old_rel, new_rel))
            if not check_only:
                dst = root / new_rel
                dst.parent.mkdir(parents=True, exist_ok=True)
                if dst.exists():
                    dst.unlink()
                src.rename(dst)

    # 2. Directory renames under crates/ and services/ (bottom-up so nested paths work cleanly)
    for tree_name, allow_macro_prefix in (("crates", True), ("services", True)):
        tree_root = root / tree_name
        if not tree_root.is_dir():
            continue
        all_dirs: list[Path] = []
        for dirpath, dirnames, _ in os.walk(tree_root):
            dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
            for d in dirnames:
                all_dirs.append(Path(dirpath) / d)
        # Sort deepest paths first
        all_dirs.sort(key=lambda p: len(p.parts), reverse=True)
        for dpath in all_dirs:
            if not dpath.exists():
                continue
            rel = dpath.relative_to(root).as_posix()
            if "/migrations" in rel and "/src/migrations" not in rel:
                continue
            bname = dpath.name
            new_bname = None
            if bname == "macrod":
                new_bname = "roxd"
            elif allow_macro_prefix and bname.startswith("macro_"):
                new_bname = "rox_" + bname[6:]
            elif allow_macro_prefix and "_macro_" in bname:
                new_bname = bname.replace("_macro_", "_rox_")
            if new_bname and new_bname != bname:
                target = dpath.parent / new_bname
                moves.append((rel, target.relative_to(root).as_posix()))
                if not check_only:
                    merge_move_dir(dpath, target)

    # 3. File renames across tracked tree
    for dirpath, dirnames, filenames in os.walk(root):
        rel_dir = Path(dirpath).relative_to(root)
        dirnames[:] = [
            d for d in dirnames
            if d not in SKIP_DIRS and not (rel_dir == Path(".") and d == ".sqlx")
        ]
        for fname in sorted(filenames):
            fpath = Path(dirpath) / fname
            rel = fpath.relative_to(root).as_posix()
            new_fname = compute_new_filename(rel, fname)
            if new_fname != fname:
                target = fpath.parent / new_fname
                moves.append((rel, target.relative_to(root).as_posix()))
                if not check_only:
                    if target.exists() or target.is_symlink():
                        target.unlink()
                    fpath.rename(target)

    return moves


CARGO_SECTION_RE = re.compile(r"^\[([^\]]+)\]", re.MULTILINE)


def rewrite_cargo_toml(text: str) -> str:
    """Rewrite package names, dependency keys, features, and paths in Cargo.toml."""
    # Rewrite relative and root-relative crate paths first
    text = CRATE_DIR_PATH_RE.sub(
        lambda m: re.sub(r"\bmacro_", "rox_", m.group(1)) + map_crate_name(m.group(2)),
        text,
    )
    text = REL_CRATE_PATH_RE.sub(lambda m: m.group(1) + map_crate_name(m.group(2)), text)
    text = text.replace("macro_bundle_updater_plugin", "rox_bundle_updater_plugin")

    # Rewrite `[...dependencies.macro_foo]` headers
    for c in sorted(RENAMED_CRATE_BASES, key=len, reverse=True):
        rc = map_crate_name(c)
        text = re.sub(
            rf"^(\[[^\]]*dependencies\.)({re.escape(c)})(\])",
            rf"\g<1>{rc}\3",
            text,
            flags=re.MULTILINE,
        )
        text = re.sub(rf'"(dep:)?{re.escape(c)}(\??/[^"]*)"', rf'"\1{rc}\2"', text)
        text = re.sub(rf'"dep:{re.escape(c)}"', f'"dep:{rc}"', text)
        text = re.sub(rf'(\bpackage\s*=\s*"){re.escape(c)}"', rf'\g<1>{rc}"', text)

    # Section-aware rewrite for `[package] name = ...` and `[...dependencies] key = ...`
    lines = text.splitlines(keepends=True)
    section = ""
    out: list[str] = []
    for line in lines:
        m_sec = re.match(r"^\s*\[([^\]]+)\]", line)
        if m_sec:
            section = m_sec.group(1).strip()
            out.append(line)
            continue
        if section == "package":
            m_name = re.match(r'^(\s*name\s*=\s*")([^"]+)(".*)$', line, re.DOTALL)
            if m_name:
                old_pkg = m_name.group(2)
                new_pkg = map_crate_name(old_pkg)
                if new_pkg != old_pkg:
                    line = f"{m_name.group(1)}{new_pkg}{m_name.group(3)}"
        elif "dependencies" in section and "dependencies." not in section:
            m_dep = re.match(r"^(\s*)(macro_[a-z0-9_]+|macrod)(\s*=|\.workspace\s*=)(.*)$", line, re.DOTALL)
            if m_dep:
                new_dep = map_crate_name(m_dep.group(2))
                line = f"{m_dep.group(1)}{new_dep}{m_dep.group(3)}{m_dep.group(4)}"
        elif section == "bin" or section.endswith("bin"):
            m_bin = re.match(r'^(\s*name\s*=\s*")(macro_[a-z0-9_]+|macrod)(".*)$', line, re.DOTALL)
            if m_bin:
                line = f"{m_bin.group(1)}{map_crate_name(m_bin.group(2))}{m_bin.group(3)}"
        out.append(line)
    return "".join(out)


def rewrite_cargo_lock(text: str) -> str:
    """Rename local packages and their edges without rewriting registry or git identities."""
    packages = tomllib.loads(text).get("package", [])
    references: dict[str, str] = {}
    local_names: dict[tuple[str, str], str] = {}
    for package in packages:
        name, version = package["name"], package["version"]
        renamed = map_crate_name(name)
        if "source" in package or renamed == name:
            continue
        local_names[name, version] = renamed
        matches = [other for other in packages if other["name"] == name]
        if len(matches) == 1:
            references[name] = renamed
        # A same-version registry/git package has a source-qualified edge;
        # Cargo's local edge has only the name and version.
        references[f"{name} {version}"] = f"{renamed} {version}"

    # Keep formatting, versions, checksums and source URLs byte-for-byte. A
    # dependency can be qualified by version or source when package names collide.
    blocks = re.split(r"(?m)(?=^\[\[package\]\]\r?$)", text)
    for index, package in enumerate(packages, 1):
        block = blocks[index]
        renamed = local_names.get((package["name"], package["version"]))
        if "source" not in package and renamed:
            block = re.sub(
                r'(?m)^(name = ")[^"]+("\r?)$',
                lambda match: f"{match[1]}{renamed}{match[2]}",
                block,
                count=1,
            )
        block = re.sub(
            r'(?m)^( ")([^"\r\n]+)(",?\r?)$',
            lambda match: f"{match[1]}{references.get(match[2], match[2])}{match[3]}",
            block,
        )
        blocks[index] = block
    return "".join(blocks)


def neutralize_upstream_workflow(text: str, wf_name: str) -> str:
    """Allow manual entry points and retain generated contracts only for their deploy jobs."""
    if wf_name not in UPSTREAM_DEPLOY_CALLERS and ".github/workflows/" in text:
        calls = re.finditer(
            r"""(?:^|[\s,{])['"]?uses['"]?[ \t]*:\s*['"]?(?:\./|[\w.-]+/[\w.-]+/)\.github/workflows/([\w.-]+)""",
            text,
        )
        for call in calls:
            if call[1] in UPSTREAM_REUSABLE_DEPLOYS:
                raise ValueError(f"{wf_name}: unreviewed caller of {call[1]}; deploys must be manual")

    if wf_name not in UPSTREAM_WORKFLOWS_DISABLE_AUTO_TRIGGERS:
        return text

    # xtask emits top-level keys and two-space event blocks. Never copy an
    # automatic event, even when it follows a workflow_call or workflow_dispatch.
    on = re.search(r"""(?m)^(?:on|'on'|"on")[ \t]*:.*\n((?:(?:[ \t#].*)?\n)*)""", text)
    if not on:
        raise ValueError(f"{wf_name}: cannot locate generated workflow triggers")
    body = text[on.end():]
    if wf_name in UPSTREAM_REUSABLE_DEPLOYS:
        blocks = re.findall(r"(?m)^  workflow_(?:call|dispatch):.*\n(?:(?:    .*|[ \t]*#.*)?\n)*", on[1])
        if not any(block.startswith("  workflow_call:") for block in blocks):
            raise ValueError(f"{wf_name}: missing generated workflow_call contract")
        events = "".join(blocks).rstrip() + "\n"
    elif wf_name == "release-production.yml":
        events = (
            "  workflow_dispatch:\n"
            "    inputs:\n"
            "      release_tag:\n"
            "        description: Confirm the selected production release tag\n"
            "        required: true\n"
            "        type: string\n"
        )
        # A dispatch is not a release event. Require explicit tag confirmation
        # on each independent root job, including the production website.
        body = body.replace(
            "    if: github.event_name == 'release'\n",
            "    if: github.event_name == 'workflow_dispatch' && github.ref_type == 'tag' && inputs.release_tag == github.ref_name\n",
        )
    else:
        events = "  workflow_dispatch: {}\n"
    return text[:on.start()] + "on:\n" + events + "\n" + body


def rewrite_text_content(rel: str, text: str) -> str:
    orig = text

    # 1. Upstream auto-deploy / noisy schedule workflow neutralization
    if rel.startswith(".github/workflows/"):
        text = neutralize_upstream_workflow(text, Path(rel).name)

    # 2. Cargo.toml specialized handling
    if rel.endswith("Cargo.toml"):
        text = rewrite_cargo_toml(text)

    # 3. NPM package scopes (@macro-inc/* -> @rox-one/*)
    for old_npm, new_npm in NPM_EXACT_RENAMES:
        text = text.replace(old_npm, new_npm)
    text = text.replace(NPM_SCOPE_FROM, NPM_SCOPE_TO)

    # 4. Crate directory paths & CLI flags & config lists
    text = CRATE_DIR_PATH_RE.sub(
        lambda m: re.sub(r"\bmacro_", "rox_", m.group(1)) + map_crate_name(m.group(2)),
        text,
    )
    text = CLI_PKG_FLAG_RE.sub(lambda m: m.group(1) + map_crate_name(m.group(2)) + m.group(3), text)
    if rel in (".config/hakari.toml", ".config/layers.toml", ".github/services-config.json") or rel.startswith("checks/"):
        for c in sorted(RENAMED_CRATE_BASES, key=len, reverse=True):
            text = re.sub(rf'"{re.escape(c)}"', f'"{map_crate_name(c)}"', text)
    else:
        text = QUOTED_CRATE_NAME_RE.sub(lambda m: m.group(1) + map_crate_name(m.group(2)) + m.group(3), text)

    # 5. File/component import path strings
    for old_s, new_s in IMPORT_STRING_SUBS:
        text = text.replace(old_s, new_s)
    text = re.sub(r"(components/icon/)macro([-\w]*\.svg)", r"\1rox\2", text)
    if rel.startswith("apps/web/"):
        text = re.sub(r"(@icon/)macro([-\w]*\.svg)", r"\1rox\2", text)

    # 6. Rust-specific crate use/extern/mod rewrites (disambiguates `rox_user_id::` crate vs `.macro_user_id` field!)
    if rel.endswith(".rs"):
        text = RUST_CRATE_USE_RE.sub(lambda m: map_crate_name(m.group(1)), text)
        text = RUST_DB_SUBMOD_PATH_RE.sub(lambda m: "::rox_" + m.group(1)[6:], text)
        text = RUST_DB_SUBMOD_USE_RE.sub(lambda m: m.group(1) + "rox_" + m.group(2)[6:], text)
        text = RUST_EXTERN_CRATE_RE.sub(lambda m: m.group(1) + map_crate_name(m.group(2)), text)
        text = re.sub(
            r"\b(use\s+(?:\{[^{}]*\b)?)("
            + "|".join(re.escape(c) for c in sorted(RENAMED_CRATE_BASES, key=len, reverse=True))
            + r")\b",
            lambda m: m.group(1) + map_crate_name(m.group(2)),
            text,
        )
        text = RUST_MOD_DECL_RE.sub(
            lambda m: m.group(0)
            if m.group(2) in PRESERVED_IDENTIFIERS
            else m.group(1)
            + (
                "roxd"
                if m.group(2) == "macrod"
                else ("rox_" + m.group(2)[6:] if m.group(2).startswith("macro_") else m.group(2).replace("_macro_", "_rox_"))
            ),
            text,
        )
        text = RUST_SUBMOD_USE_INFIX_RE.sub(
            lambda m: m.group(0)
            if m.group(2) in PRESERVED_IDENTIFIERS
            else m.group(1) + m.group(2).replace("_macro_", "_rox_"),
            text,
        )
        text = RUST_NONMIGRATION_SQL_PATH_RE.sub(
            lambda m: m.group(1)
            + (
                m.group(2)
                .replace("_macro_", "_rox_")
                .replace("_macro.", "_rox.")
                .replace("_macrotation_", "_roxtation_")
                .replace("_macrod_", "_roxd_")
            )
            + m.group(3),
            text,
        )

    # 7. Code & UI identifier tokens (skips PRESERVED_IDENTIFIERS automatically)
    # Do not rewrite historical doc prose changelogs under apps/docs/changelog or legal notices
    text = IDENTIFIER_TOKEN_RE.sub(lambda m: transform_identifier_token(m.group(0)), text)

    # 8. Native Tauri / iOS / Android bundle, CSS, Groma, and test gates required by check-old-brand.sh
    text = text.replace("com.macro.app.prod", "com.rox.one")
    text = text.replace("com.macro.app.e2e", "com.rox.one.e2e")
    text = text.replace("com.macro.workspace.mobile", "com.rox.one.mobile")
    text = text.replace("com.macro.workspace", "com.rox.one")
    text = text.replace("Java_com_macro_workspace_mobile_", "Java_com_rox_one_mobile_")
    text = text.replace("package com.macro.workspace.mobile", "package com.rox.one.mobile")
    text = text.replace('"com.macro.app"', '"com.rox.one"')
    text = text.replace("BuildableName = \"macro.app\"", "BuildableName = \"rox.app\"")
    text = text.replace("arm64-sim/macro.app", "arm64-sim/rox.app")
    text = text.replace("macro-bundle-build", "rox-bundle-build")
    text = text.replace("__MACRO_BUNDLE_BUILD__", "__ROX_BUNDLE_BUILD__")
    text = text.replace("macro-manifest-", "rox-manifest-")
    text = text.replace("macro-desktop-cef", "rox-desktop-cef")
    text = text.replace("macro-collab-line", "rox-collab-line")
    text = text.replace("macro-android-", "rox-android-")
    if rel.startswith("apps/web/tests/"):
        text = text.replace("macro.app", "rox.one")
        text = text.replace("macro-e2e", "rox-e2e")
        text = text.replace("macro-qa", "rox-qa")
        text = text.replace("macro-task03", "rox-task03")
    if not should_preserve_legacy_macro_com(rel):
        text = LEGACY_MACRO_DOMAIN_RE.sub(_replace_macro_com_match, text)
        text = text.replace("@macrodotcom", "@roxdotone")
    if rel == "docs/development/running-locally.md":
        text = text.replace("macro.dev", "rox.one")
    if rel.startswith("groma/"):
        text = text.replace("systems/macro", "systems/rox")
        text = text.replace("macro-web", "rox-web")
        text = text.replace("src-macro", "src-rox")

    # 9. HTML <title> Macro -> Rox check in apps/web and apps/marketing
    if rel.endswith(".html") and Path(rel).parent.as_posix() in (
        "apps/web", "apps/marketing", "apps/marketing/public/startups"
    ):
        text = HTML_TITLE_RE.sub(
            lambda m: m.group(1) + STANDALONE_MACRO_WORD_RE.sub("Rox", m.group(2)) + m.group(3),
            text,
        )

    # 10. Strip third-party Macro Inc. advertising / analytics pixels & measurement IDs
    if rel in ("apps/marketing/index.html", "apps/marketing/start.html"):
        text = re.sub(
            r'\s*<link\s+rel="preconnect"\s+href="https://www\.googletagmanager\.com"\s*/>\n?',
            "\n",
            text,
        )
        text = re.sub(
            r"\s*<script>\s*// Production pixel only\.[\s\S]*?639142540393286[\s\S]*?</script>\n?",
            "\n",
            text,
        )
    if rel.startswith(("apps/web/", "apps/marketing/")):
        text = text.replace("'G-52HPEL3FTV'", "(import.meta.env.VITE_ROX_GA_ID ?? '')")
        text = text.replace('"G-52HPEL3FTV"', '(import.meta.env.VITE_ROX_GA_ID ?? "")')
        text = text.replace("'AW-11035820781'", "(import.meta.env.VITE_ROX_GOOGLE_ADS_ID ?? '')")
        text = text.replace('"AW-11035820781"', '(import.meta.env.VITE_ROX_GOOGLE_ADS_ID ?? "")')
        text = text.replace("'GTM-M58X7PJ8'", "''")
        text = text.replace("GTM-M58X7PJ8", "rox-gtm-disabled")
        text = text.replace("'639142540393286'", "(import.meta.env.VITE_ROX_META_PIXEL_ID ?? '')")
        text = text.replace("pixel 639142540393286", "production Meta pixel")
        text = text.replace("639142540393286", "000000000000000")
        text = text.replace("'lCHSCIntvaccEO2FpY4p'", "''")
        text = text.replace("'Gk2rCI7svaccEO2FpY4p'", "''")

    # 11. Tauri desktop & mobile configs, Apple Info.plists, Windows NSIS hooks, and Crashpad cfg
    if (rel.startswith("apps/web/tauri/") or rel.startswith("apps/web/tests/native/")) and rel.endswith("conf.json"):
        text = re.sub(r'("productName"\s*:\s*")Macro E2E(")', r"\1Rox E2E\2", text)
        text = re.sub(r'("productName"\s*:\s*")Macro(")', r"\1Rox\2", text)
        text = re.sub(r'("productName"\s*:\s*")macro(")', r"\1rox\2", text)
        text = re.sub(r'("title"\s*:\s*")Macro E2E(")', r"\1Rox E2E\2", text)
        text = re.sub(r'("title"\s*:\s*")Macro(")', r"\1Rox\2", text)
        text = re.sub(r'("mainBinaryName"\s*:\s*")Macro(")', r"\1Rox\2", text)
        text = re.sub(r'("publisher"\s*:\s*")Macro(")', r"\1Rox\2", text)
        text = re.sub(r'("schemes?"\s*:\s*\[\s*")macro("\s*\])', r"\1rox\2", text)
    if rel.startswith("apps/web/tauri/") and rel.endswith(".plist"):
        text = text.replace("<string>Macro</string>", "<string>Rox</string>")
        text = text.replace("<string>macro</string>", "<string>rox</string>")
        text = text.replace("Macro uses ", "Rox uses ")
    if rel.startswith("apps/web/tauri/") and rel.endswith(".nsh"):
        text = text.replace(r"$INSTDIR\macrod.exe", r"$INSTDIR\roxd.exe")
        text = text.replace("Macro.exe", "Rox.exe")
        text = text.replace("macro://", "rox://")
    if rel.startswith("apps/web/tauri/") and rel.endswith("crash_reporter.cfg"):
        text = text.replace("ProductName=Macro", "ProductName=Rox")

    return text if text != orig else orig


def rewrite_files(root: Path, check_only: bool) -> list[str]:
    changed: list[str] = []
    for dirpath, dirnames, filenames in os.walk(root):
        rel_dir = Path(dirpath).relative_to(root)
        dirnames[:] = [
            d for d in dirnames
            if d not in SKIP_DIRS and not (rel_dir == Path(".") and d == ".sqlx")
        ]
        for fname in sorted(filenames):
            fpath = Path(dirpath) / fname
            if fpath.is_symlink():
                # Update symlink target if it pointed to a renamed file
                target = os.readlink(fpath)
                new_target = target.replace("macro_", "rox_") if "macro_" in target else target
                if new_target != target:
                    changed.append(fpath.relative_to(root).as_posix())
                    if not check_only:
                        fpath.unlink()
                        fpath.symlink_to(new_target)
                continue
            rel = fpath.relative_to(root).as_posix()
            if is_protected_rel(rel) or is_fixture_or_snapshot(rel):
                continue
            ext = fpath.suffix.lower()
            is_domain_only = ext in DOMAIN_ONLY_EXTENSIONS
            if not is_domain_only and ext not in TEXT_EXTENSIONS and fname not in TEXT_FILENAMES:
                continue
            try:
                raw = fpath.read_bytes()
            except OSError:
                continue
            if b"\0" in raw[:8192]:
                continue
            try:
                text = raw.decode("utf-8")
            except UnicodeDecodeError:
                continue
            if fname == "Cargo.lock":
                new_text = rewrite_cargo_lock(text)
            elif is_domain_only:
                new_text = LEGACY_MACRO_DOMAIN_RE.sub(_replace_macro_com_match, text) if not should_preserve_legacy_macro_com(rel) else text
            else:
                new_text = rewrite_text_content(rel, text)
            if new_text != text:
                changed.append(rel)
                if not check_only:
                    fpath.write_bytes(new_text.encode("utf-8"))
    return changed


def rehash_sqlx_cache(root: Path, check_only: bool) -> list[str]:
    """Deterministically update identifiers & column descriptors in .sqlx/query-*.json and recompute SHA-256."""
    sqlx_dir = root / ".sqlx"
    if not sqlx_dir.is_dir():
        return []
    modified: list[str] = []
    pending_writes: list[tuple[Path, Path, str]] = []
    repl = lambda m: transform_identifier_token(m.group(0))
    for qfile in sorted(sqlx_dir.glob("query-*.json")):
        raw = qfile.read_text(encoding="utf-8")
        if "macro" not in raw.lower():
            continue
        data = json.loads(raw)
        query = data.get("query", "")
        new_query = IDENTIFIER_TOKEN_RE.sub(repl, query)
        new_query = LEGACY_MACRO_DOMAIN_RE.sub(_replace_macro_com_match, new_query)
        changed_cols = False
        for col in data.get("describe", {}).get("columns", []):
            cname = col.get("name", "")
            new_cname = IDENTIFIER_TOKEN_RE.sub(repl, cname)
            if new_cname != cname:
                col["name"] = new_cname
                changed_cols = True
        if new_query == query and not changed_cols:
            continue
        new_hash = hashlib.sha256(new_query.encode("utf-8")).hexdigest()
        data["query"] = new_query
        data["hash"] = new_hash
        modified.append(qfile.relative_to(root).as_posix())
        if not check_only:
            out_path = sqlx_dir / f"query-{new_hash}.json"
            rendered = json.dumps(data, indent=2) + "\n"
            pending_writes.append((qfile, out_path, rendered))
    if not check_only and pending_writes:
        target_paths = {out_p for _, out_p, _ in pending_writes}
        for old_p, out_p, _ in pending_writes:
            if old_p != out_p and old_p not in target_paths and old_p.exists():
                old_p.unlink()
        for _, out_p, rendered in pending_writes:
            out_p.write_text(rendered, encoding="utf-8")
    return modified


def apply_downstream_patches(root: Path, check_only: bool) -> list[str]:
    """Apply structural compatibility shims (rox| + macro| dual ID parser, JWT claim alias)."""
    patched: list[str] = []

    # 1. Dual prefix parser in rox_user_id/src/user_id.rs (works in flat OR hexagonal path!)
    candidates = list(root.glob("crates/**/rox_user_id/src/user_id.rs")) + list(
        root.glob("crates/**/macro_user_id/src/user_id.rs")
    )
    for uid_file in candidates:
        txt = uid_file.read_text(encoding="utf-8")
        new_txt = txt
        if 'const LEGACY_PREFIX: &str = "macro";' not in new_txt and 'const ROX_PREFIX: &str = "macro";' in new_txt:
            new_txt = new_txt.replace(
                'const ROX_PREFIX: &str = "macro";',
                'const ROX_PREFIX: &str = "rox";\nconst LEGACY_PREFIX: &str = "macro";',
            )
        if "tag(ROX_PREFIX).and(char('|'))" in new_txt and "alt((tag(ROX_PREFIX), tag(LEGACY_PREFIX)))" not in new_txt:
            if "branch::alt" not in new_txt:
                new_txt = new_txt.replace("bytes::complete::tag,", "branch::alt, bytes::complete::tag,")
            new_txt = new_txt.replace(
                "tag(ROX_PREFIX).and(char('|'))",
                "alt((tag(ROX_PREFIX), tag(LEGACY_PREFIX))).and(char('|'))",
            )
        if "const LEGACY_PREFIX: &str" in new_txt and 'format!("{}|{}", ROX_PREFIX, email)' in new_txt:
            new_txt = new_txt.replace(
                'format!("{}|{}", ROX_PREFIX, email)',
                'format!("{}|{}", LEGACY_PREFIX, email)',
            )
        if new_txt != txt:
            patched.append(uid_file.relative_to(root).as_posix())
            if not check_only:
                uid_file.write_text(new_txt, encoding="utf-8")

    # 2. Replace legacy Macro 'M' vector glyph inside rox-logo-badge.svg and marketing icon-home.svg
    badge_svg = root / "apps/web/src/components/icon/rox-logo-badge.svg"
    if badge_svg.is_file():
        b_txt = badge_svg.read_text(encoding="utf-8")
        if "m6.25 4.038-2.242" in b_txt:
            new_badge = (
                '<svg width="100%" height="100%" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">\n'
                '  <defs>\n'
                '    <mask id="hole">\n'
                '      <rect width="100%" height="100%" fill="white"/>\n'
                '      <circle r="5" cx="21" cy="3" fill="black"/>\n'
                '    </mask>\n'
                '  </defs>\n'
                '  <image mask="url(#hole)" href="/rox-mark.png" width="24" height="24" preserveAspectRatio="xMidYMid slice"/>\n'
                '</svg>\n'
            )
            patched.append("apps/web/src/components/icon/rox-logo-badge.svg")
            if not check_only:
                badge_svg.write_text(new_badge, encoding="utf-8")

    home_svg = root / "apps/marketing/src/assets/icons/icon-home.svg"
    if home_svg.is_file():
        h_txt = home_svg.read_text(encoding="utf-8")
        if "m6.25 4.038-2.242" in h_txt:
            new_home = (
                '<svg width="100%" height="100%" fill="currentColor" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">\n'
                '  <path d="M3 10.5L12 3l9 7.5V20a1 1 0 0 1-1 1h-5.5v-6h-5v6H4a1 1 0 0 1-1-1v-9.5z"/>\n'
                '</svg>\n'
            )
            patched.append("apps/marketing/src/assets/icons/icon-home.svg")
            if not check_only:
                home_svg.write_text(new_home, encoding="utf-8")

    # 3. Dual-prefix parser compatibility in frontend roxId.ts (accepts both `macro|` and `rox|`)
    rox_id_ts = root / "apps/web/src/lib/core/user/roxId.ts"
    if rox_id_ts.is_file():
        rt_txt = rox_id_ts.read_text(encoding="utf-8")
        new_rt = rt_txt.replace(
            "return str.startsWith('macro|') && str.slice(6).includes('@');",
            "return (str.startsWith('macro|') && str.slice(6).includes('@')) || (str.startsWith('rox|') && str.slice(4).includes('@'));",
        ).replace(
            "return id.slice(6);",
            "return id.startsWith('rox|') ? id.slice(4) : id.slice(6);",
        )
        if new_rt != rt_txt:
            patched.append("apps/web/src/lib/core/user/roxId.ts")
            if not check_only:
                rox_id_ts.write_text(new_rt, encoding="utf-8")

    # 4. Keep exported GraphQL SDL contract byte-for-byte synced with Rust async_graphql schema
    schema_gql = root / "static_assets/schema.graphql"
    if schema_gql.is_file():
        sg_txt = schema_gql.read_text(encoding="utf-8")
        new_sg = sg_txt.replace(
            "\t\"\"\"\n\tMacro user that owns the inbox.\n\t\"\"\"\n\troxId: String!",
            "\t\"\"\"\n\tRox user that owns the inbox.\n\t\"\"\"\n\troxId: String!",
        )
        rox_enum_block = (
            "\t\"\"\"\n\tMicrosoft Outlook and Microsoft 365.\n\t\"\"\"\n\tOUTLOOK\n"
            "\t\"\"\"\n\tThe account's first-party Rox mailbox.\n\t\"\"\"\n\tROX\n"
            "\t\"\"\"\n\tA mailbox connected over IMAP and SMTP.\n\t\"\"\"\n\tIMAP"
        )
        old_enum_block = (
            "\t\"\"\"\n\tMicrosoft Outlook and Microsoft 365.\n\t\"\"\"\n\tOUTLOOK\n"
            "\t\"\"\"\n\tA mailbox connected over IMAP and SMTP.\n\t\"\"\"\n\tIMAP"
        )
        if "\n\tROX\n" not in new_sg and old_enum_block in new_sg:
            new_sg = new_sg.replace(old_enum_block, rox_enum_block, 1)
        if new_sg != sg_txt:
            patched.append("static_assets/schema.graphql")
            if not check_only:
                schema_gql.write_text(new_sg, encoding="utf-8")

    # 5. Ensure https://app.rox.one is explicitly allowed in Axum & sync_service CORS lists
    for cors_rel in (
        "crates/platform/http/rox_cors/src/lib.rs",
        "services/sync_service/src/inbound/cors.rs",
    ):
        cors_file = root / cors_rel
        if cors_file.is_file():
            c_txt = cors_file.read_text(encoding="utf-8")
            new_c = c_txt
            if '"https://app.rox.one"' not in new_c and '"https://rox.one",' in new_c:
                new_c = new_c.replace(
                    '"https://rox.one",',
                    '"https://rox.one",\n    "https://app.rox.one",',
                    1,
                )
                new_c = new_c.replace(
                    "static ALLOWED_ORIGINS: [&str; 11] = [",
                    "static ALLOWED_ORIGINS: [&str; 12] = [",
                )
            if new_c != c_txt:
                patched.append(cors_rel)
                if not check_only:
                    cors_file.write_text(new_c, encoding="utf-8")

    # 6. Keep useChannelsContext compatibility alias for Rox mailbox settings after upstream ChannelDirectory refactor
    channels_ts = root / "apps/web/src/lib/core/context/channels.ts"
    if channels_ts.is_file():
        ch_txt = channels_ts.read_text(encoding="utf-8")
        if "useChannelDirectory," in ch_txt and "export const useChannelsContext =" not in ch_txt:
            anchor = "  (props: ChannelDirectoryProviderProps): ChannelDirectory => props.directory\n);"
            if anchor in ch_txt:
                new_ch = ch_txt.replace(
                    anchor,
                    anchor + "\n\nexport const useChannelsContext = useChannelDirectory;",
                    1,
                )
                patched.append("apps/web/src/lib/core/context/channels.ts")
                if not check_only:
                    channels_ts.write_text(new_ch, encoding="utf-8")

    # 7. Export Rox SDK client alias alongside class Macro in packages/sdk/src/macro.ts (satisfies TypeDoc AST & rox-alias.test.ts)
    sdk_macro_ts = root / "packages/sdk/src/macro.ts"
    if sdk_macro_ts.is_file():
        sm_txt = sdk_macro_ts.read_text(encoding="utf-8")
        new_sm = sm_txt
        if "export class Macro<" in new_sm and "export const Rox = Macro;" not in new_sm:
            sdk_anchor = (
                "  requestedAs(user: User): Macro<T> {\n"
                "    return new Macro({ ...this.opts, requestedAs: user.id });\n"
                "  }\n"
                "}"
            )
            if sdk_anchor in new_sm:
                sdk_repl = (
                    sdk_anchor
                    + "\n\nObject.defineProperty(Macro, 'name', { value: 'Rox' });\n"
                    + "/** @hidden */\n"
                    + "export const Rox = Macro;\n"
                    + "/** @hidden */\n"
                    + "export type Rox<T extends RoxOpts = RoxOpts> = Macro<T>;"
                )
                new_sm = new_sm.replace(sdk_anchor, sdk_repl, 1)
        elif (
            "Object.defineProperty(Macro, 'name', { value: 'Rox' });\n"
            "export const Rox = Macro;\n"
            "export type Rox<T extends RoxOpts = RoxOpts> = Macro<T>;"
        ) in new_sm:
            new_sm = new_sm.replace(
                "Object.defineProperty(Macro, 'name', { value: 'Rox' });\n"
                "export const Rox = Macro;\n"
                "export type Rox<T extends RoxOpts = RoxOpts> = Macro<T>;",
                "Object.defineProperty(Macro, 'name', { value: 'Rox' });\n"
                "/** @hidden */\n"
                "export const Rox = Macro;\n"
                "/** @hidden */\n"
                "export type Rox<T extends RoxOpts = RoxOpts> = Macro<T>;",
                1,
            )
        if new_sm != sm_txt:
            patched.append("packages/sdk/src/macro.ts")
            if not check_only:
                sdk_macro_ts.write_text(new_sm, encoding="utf-8")

    return patched


def purge_legacy_artifacts(root: Path, check_only: bool) -> list[str]:
    """Delete explicitly upstream postmortems and legacy logo binaries."""
    purged: list[str] = []

    pm_root = root / "postmortems"
    if pm_root.is_dir():
        for child in sorted(pm_root.iterdir()):
            if not child.is_dir() or child.is_symlink() or not re.fullmatch(r"\d{4}", child.name):
                continue
            for postmortem in sorted(child.glob("*.md")):
                if postmortem.is_symlink():
                    continue
                # The primary PR link identifies provenance; a year directory
                # also contains this fork's new fixes. Prior-art citations do
                # not make an authored postmortem an upstream record.
                header = postmortem.read_text(encoding="utf-8").split("\n## ", 1)[0]
                number = re.search(r"(?m)^pr: (\d+)$", header)
                primary = re.search(r"(?m)^\[(?:PR\s+)?#(\d+)\]\((https://github\.com/[^)\s]+)\)", header)
                if not number or not primary or number[1] != primary[1]:
                    continue
                if primary[2] != f"https://github.com/macro-inc/macro/pull/{number[1]}":
                    continue
                purged.append(postmortem.relative_to(root).as_posix())
                if not check_only:
                    postmortem.unlink()

    for rel in LEGACY_PURGE_PATHS:
        target = root / rel
        if target.exists() or target.is_symlink():
            purged.append(rel)
            if not check_only:
                if target.is_dir() and not target.is_symlink():
                    shutil.rmtree(target)
                else:
                    target.unlink()

    return purged


def run_engine(root: Path, check_only: bool = False) -> dict[str, int]:
    purged = purge_legacy_artifacts(root, check_only=check_only)
    moves = rename_paths(root, check_only=check_only)
    rewritten = rewrite_files(root, check_only=check_only)
    sqlx_updated = rehash_sqlx_cache(root, check_only=check_only)
    patched = apply_downstream_patches(root, check_only=check_only)
    return {
        "moved_paths": len(moves) + len(purged),
        "rewritten_files": len(rewritten),
        "sqlx_rehashed": len(sqlx_updated),
        "downstream_patches": len(patched),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("."), help="Repository root directory")
    parser.add_argument("--check", action="store_true", help="Check idempotency without modifying files")
    args = parser.parse_args(argv)

    root = args.root.resolve(strict=True)
    summary = run_engine(root, check_only=args.check)
    total = sum(summary.values())
    mode = "check" if args.check else "apply"
    print(f"rox-rebrand ({mode}): {json.dumps(summary, sort_keys=True)}")
    if args.check and total > 0:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
