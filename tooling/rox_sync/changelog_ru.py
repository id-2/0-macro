#!/usr/bin/env python3
"""Automatic Russian Two-Group Changelog generator for ROX daily releases.

Structure (100% Russian):
  1. Group 1 (Top): Наши изменения (Rox · id-2/0-macro)
     -> Grouped by Product Surface -> Bullet points in Russian + PR link
  2. Group 2 (Bottom): Обновления из Upstream (macro-inc/macro)
     -> Grouped by Product Surface -> Bullet points in Russian + PR link
"""

from __future__ import annotations

from collections import defaultdict
from dataclasses import dataclass
import json
from pathlib import Path
import re
import subprocess
import urllib.error
import urllib.request
from typing import Any

from agent_fixer import LLMClient

PRODUCT_SURFACES_ORDER: tuple[str, ...] = (
    "Аккаунт, авторизация и безопасность",
    "AI-агенты, сессии и автоматизации",
    "Расширения и маркетплейс",
    "Чаты, каналы и звонки",
    "Почта и календарь",
    "Документы, таблицы, базы данных и хранилище",
    "Клиентские приложения, интерфейс и локализация",
    "Платформа, инфраструктура и сборка",
)

CYRILLIC_RE = re.compile(r"[А-Яа-яЁё]")
PR_SUFFIX_RE = re.compile(r"\(#(\d+)\)\s*$")
MERGE_PR_RE = re.compile(r"Merge pull request #(\d+)\b", re.IGNORECASE)
CONVENTIONAL_PREFIX_RE = re.compile(r"^(feat|fix|perf|refactor|chore|docs|test|build|ci|style|revert)(?:\(([^)]+)\))?!?:\s*", re.IGNORECASE)


@dataclass
class ChangeEntry:
    group: str  # "rox" | "upstream"
    repo_slug: str
    pr_number: int | None
    pr_url: str
    commit_sha: str
    raw_title: str
    surface: str
    summary_ru: str = ""


def classify_product_surface(paths: list[str], raw_title: str = "") -> str:
    joined = " ".join(paths).lower() + " " + raw_title.lower()
    if any(k in joined for k in ("extensions/", "extension_catalog", "extension_manifest", "extension_packages", "ext-")):
        return "Расширения и маркетплейс"
    if any(k in joined for k in (
        "rox_account", "rox_auth", "macro_auth", "authentication_service", "gtm_invite",
        "onboarding", "passwords", "user_api_key", "enterprise", "auth-view", "sign-in", "signin",
    )):
        return "Аккаунт, авторизация и безопасность"
    if any(k in joined for k in (
        "crates/ai/", "agent_harness", "agent_inmem", "agent_session", "agent_trigger",
        "roxd", "macrod", "scheduled_action", "routines", "team_agents", "universal_input",
        "cursor_cloud_agents", "code_execution", "suggestions", "teammate",
    )):
        return "AI-агенты, сессии и автоматизации"
    if any(k in joined for k in ("crates/email/", "email_service", "email_refresh", "gmail", "imap", "crates/calendar/", "calendar")):
        return "Почта и календарь"
    if any(k in joined for k in ("crates/comms/", "channels", "messages", "contacts", "call", "notification", "unfurl")):
        return "Чаты, каналы и звонки"
    if any(k in joined for k in (
        "crates/documents/", "crates/databases/", "document_storage", "crm", "pptx",
        "spreadsheet", "ironcalc", "lexical", "crates/search/", "soup", "s3_gateway", "forms",
    )):
        return "Документы, таблицы, базы данных и хранилище"
    if any(k in joined for k in ("apps/web/", "apps/marketing/", "tauri", "i18n", "locales", "dynamic_ui", "rox-mark")):
        return "Клиентские приложения, интерфейс и локализация"
    return "Платформа, инфраструктура и сборка"


VERB_MAP_RU: dict[str, str] = {
    "feat": "Добавлено",
    "fix": "Исправлено",
    "perf": "Ускорено",
    "refactor": "Оптимизирована структура",
    "docs": "Обновлена документация",
    "test": "Расширено тестовое покрытие",
    "ci": "Обновлён CI-конвейер",
    "build": "Обновлена сборка",
    "chore": "Обновлено обслуживание",
    "style": "Уточнено оформление",
    "revert": "Откачено изменение",
}

PHRASE_SUBS_RU: tuple[tuple[str, str], ...] = (
    ("Macro", "Rox"),
    ("macro.com", "rox.one"),
    ("@macro-inc/", "@rox-one/"),
    ("macrod", "roxd"),
    ("upstream sync", "синхронизация с upstream"),
    ("deep rebrand", "глубокий ребренд"),
    ("sign-in", "вход в аккаунт"),
    ("sign in", "вход в аккаунт"),
    ("login", "авторизация"),
    ("feature flag", "фича-флаг"),
    ("feature flags", "фича-флаги"),
    ("worktree", "рабочее дерево git"),
    ("pull request", "пул-реквест"),
    ("memory leak", "утечка памяти"),
    ("race condition", "состояние гонки"),
    ("dark mode", "тёмная тема"),
    ("light mode", "светлая тема"),
    ("keyboard shortcut", "горячая клавиша"),
    ("notifications", "уведомления"),
    ("notification", "уведомление"),
    ("onboarding", "онбординг"),
    ("permissions", "права доступа"),
    ("permission", "право доступа"),
    ("calendar", "календарь"),
    ("spreadsheet", "таблицы"),
    ("database", "база данных"),
    ("search", "поиск"),
    ("attachments", "вложения"),
    ("attachment", "вложение"),
)

LEAD_VERB_EN_TO_RU: tuple[tuple[re.Pattern[str], str], ...] = (
    (re.compile(r"^add\s+", re.IGNORECASE), "добавлена поддержка: "),
    (re.compile(r"^implement\s+", re.IGNORECASE), "реализовано: "),
    (re.compile(r"^support\s+", re.IGNORECASE), "добавлена поддержка: "),
    (re.compile(r"^fix\s+", re.IGNORECASE), "устранена ошибка: "),
    (re.compile(r"^prevent\s+", re.IGNORECASE), "предотвращено: "),
    (re.compile(r"^handle\s+", re.IGNORECASE), "добавлена обработка: "),
    (re.compile(r"^remove\s+", re.IGNORECASE), "удалено: "),
    (re.compile(r"^drop\s+", re.IGNORECASE), "убрано: "),
    (re.compile(r"^delete\s+", re.IGNORECASE), "удалено: "),
    (re.compile(r"^update\s+", re.IGNORECASE), "обновлено: "),
    (re.compile(r"^upgrade\s+", re.IGNORECASE), "обновлено: "),
    (re.compile(r"^bump\s+", re.IGNORECASE), "обновлена версия: "),
    (re.compile(r"^improve\s+", re.IGNORECASE), "улучшено: "),
    (re.compile(r"^optimize\s+", re.IGNORECASE), "оптимизировано: "),
    (re.compile(r"^speed up\s+", re.IGNORECASE), "ускорено: "),
    (re.compile(r"^refactor\s+", re.IGNORECASE), "переработано: "),
    (re.compile(r"^split\s+", re.IGNORECASE), "разделён модуль: "),
    (re.compile(r"^extract\s+", re.IGNORECASE), "выделен компонент: "),
    (re.compile(r"^move\s+", re.IGNORECASE), "перенесено: "),
    (re.compile(r"^rename\s+", re.IGNORECASE), "переименовано: "),
    (re.compile(r"^sync\s+", re.IGNORECASE), "синхронизировано: "),
    (re.compile(r"^integrate\s+", re.IGNORECASE), "интегрировано: "),
    (re.compile(r"^restore\s+", re.IGNORECASE), "восстановлено: "),
    (re.compile(r"^guard\s+", re.IGNORECASE), "добавлена защита: "),
    (re.compile(r"^enforce\s+", re.IGNORECASE), "закреплено правило: "),
    (re.compile(r"^allow\s+", re.IGNORECASE), "разрешено: "),
    (re.compile(r"^enable\s+", re.IGNORECASE), "включено: "),
    (re.compile(r"^disable\s+", re.IGNORECASE), "отключено: "),
    (re.compile(r"^use\s+", re.IGNORECASE), "переведено на использование: "),
    (re.compile(r"^keep\s+", re.IGNORECASE), "сохранено поведение: "),
    (re.compile(r"^make\s+", re.IGNORECASE), "обновлено поведение: "),
    (re.compile(r"^preserve\s+", re.IGNORECASE), "сохранено: "),
    (re.compile(r"^avoid\s+", re.IGNORECASE), "исключено: "),
    (re.compile(r"^clean up\s+", re.IGNORECASE), "очищено: "),
)


def translate_subject_to_russian_fallback(raw_title: str, surface: str) -> str:
    """Deterministic Russian editorial fallback when external LLM is unavailable."""
    cleaned = PR_SUFFIX_RE.sub("", raw_title.strip()).strip()
    m = CONVENTIONAL_PREFIX_RE.match(cleaned)
    prefix_kind = m.group(1).lower() if m else ""
    scope = (m.group(2) or "").strip() if m else ""
    body = cleaned[m.end():].strip() if m else cleaned

    for old_s, new_s in PHRASE_SUBS_RU:
        body = re.sub(re.escape(old_s), new_s, body, flags=re.IGNORECASE if old_s.islower() else 0)
        scope = scope.replace(old_s, new_s)

    if CYRILLIC_RE.search(body):
        res = body[0].upper() + body[1:] if body else "Обновление подсистемы"
        return res.rstrip(".")

    matched_lead = False
    for pat, repl_ru in LEAD_VERB_EN_TO_RU:
        if pat.search(body):
            body = pat.sub(repl_ru, body, count=1)
            matched_lead = True
            break

    verb_ru = VERB_MAP_RU.get(prefix_kind, "Обновлено")
    scope_note = f" (`{scope}`)" if scope else ""
    if matched_lead:
        sentence = f"{body[0].upper() + body[1:]}{scope_note}"
    else:
        sentence = f"{verb_ru}{scope_note}: {body}"
    return sentence.rstrip(".")


def translate_entries_to_russian(entries: list[ChangeEntry], llm: LLMClient | None = None) -> None:
    """Populate `entry.summary_ru` in 100% natural Russian (LLM batched translation + deterministic fallback)."""
    if not entries:
        return

    if llm is not None and llm.enabled:
        batch_size = 25
        for start in range(0, len(entries), batch_size):
            batch = entries[start : start + batch_size]
            items_payload = [
                {"idx": i, "surface": e.surface, "title": PR_SUFFIX_RE.sub("", e.raw_title).strip()}
                for i, e in enumerate(batch)
            ]
            system_prompt = (
                "Ты — технический редактор релизных заметок продукта Rox на русском языке.\n"
                "Переведи и сформулируй каждый пункт списка изменений в одну лаконичную, понятную фразу на чистом русском языке.\n"
                "Правила:\n"
                "1. Строго на русском языке (имена крейтов/API/файлов можно оставлять в `backticks`, но весь текст — только по-русски).\n"
                "2. Никаких префиксов вроде feat:, fix:, chore:, PR #123 в тексте пункта.\n"
                "3. Любые упоминания старого бренда Macro заменяй на Rox.\n"
                "4. Верни строго JSON: {\"items\": [{\"idx\": 0, \"ru\": \"текст пункта без точки на конце\"}]}"
            )
            user_prompt = json.dumps({"changes": items_payload}, ensure_ascii=False)
            try:
                resp = llm.complete_json(system_prompt, user_prompt, max_tokens=4096)
                mapped = {int(it["idx"]): str(it["ru"]).strip().rstrip(".") for it in (resp.get("items") or []) if "idx" in it and "ru" in it}
                for i, entry in enumerate(batch):
                    cand = mapped.get(i, "")
                    if cand and CYRILLIC_RE.search(cand):
                        entry.summary_ru = STANDALONE_MACRO_SUB(cand)
            except Exception:
                pass

    for entry in entries:
        if not entry.summary_ru or not CYRILLIC_RE.search(entry.summary_ru):
            entry.summary_ru = translate_subject_to_russian_fallback(entry.raw_title, entry.surface)


def STANDALONE_MACRO_SUB(text: str) -> str:
    return re.sub(r"(?<![A-Za-z0-9_/-])Macro(?![A-Za-z0-9_-])", "Rox", text)


def _github_get(url: str, token: str | None) -> Any:
    headers = {
        "Accept": "application/vnd.github+json",
        "User-Agent": "rox-changelog-ru/3.0",
    }
    if token:
        headers["Authorization"] = f"Bearer {token}"
    req = urllib.request.Request(url, headers=headers, method="GET")
    with urllib.request.urlopen(req, timeout=15) as resp:
        return json.loads(resp.read().decode("utf-8"))


def _git_changed_paths(bare_repo: Path, sha: str) -> list[str]:
    res = subprocess.run(
        ["git", "--no-pager", "-C", str(bare_repo), "diff-tree", "--no-commit-id", "--name-only", "-r", "-m", "--first-parent", sha],
        capture_output=True,
        text=True,
    )
    return [line.strip() for line in res.stdout.splitlines() if line.strip()][:50]


def collect_rox_entries(
    bare_repo: Path,
    repo_slug: str,
    prev_target_sha: str | None,
    new_target_sha: str,
    github_token: str | None = None,
    *,
    extra_pr: dict[str, Any] | None = None,
) -> list[ChangeEntry]:
    """Collect Group 1 (Rox / id-2/0-macro) merged PRs in `prev_target_sha..new_target_sha`."""
    entries_by_key: dict[str, ChangeEntry] = {}

    if prev_target_sha and prev_target_sha != new_target_sha:
        rev_range = f"{prev_target_sha}..{new_target_sha}"
        res = subprocess.run(
            ["git", "--no-pager", "-C", str(bare_repo), "log", "--first-parent", "--format=%H%x09%s", rev_range],
            capture_output=True,
            text=True,
        )
        for line in res.stdout.splitlines():
            if "\t" not in line:
                continue
            sha, subj = line.split("\t", 1)
            pr_num: int | None = None
            m_merge = MERGE_PR_RE.search(subj)
            m_squash = PR_SUFFIX_RE.search(subj)
            if m_merge:
                pr_num = int(m_merge.group(1))
            elif m_squash:
                pr_num = int(m_squash.group(1))

            title = subj
            pr_url = f"https://github.com/{repo_slug}/commit/{sha}"
            if github_token:
                try:
                    if pr_num is not None:
                        pr_data = _github_get(f"https://api.github.com/repos/{repo_slug}/pulls/{pr_num}", github_token)
                        title = str(pr_data.get("title") or subj)
                        pr_url = str(pr_data.get("html_url") or f"https://github.com/{repo_slug}/pull/{pr_num}")
                    else:
                        prs = _github_get(f"https://api.github.com/repos/{repo_slug}/commits/{sha}/pulls", github_token)
                        if isinstance(prs, list) and prs:
                            pr_num = int(prs[0]["number"])
                            title = str(prs[0].get("title") or subj)
                            pr_url = str(prs[0].get("html_url") or f"https://github.com/{repo_slug}/pull/{pr_num}")
                except Exception:
                    if pr_num is not None:
                        pr_url = f"https://github.com/{repo_slug}/pull/{pr_num}"
            elif pr_num is not None:
                pr_url = f"https://github.com/{repo_slug}/pull/{pr_num}"

            paths = _git_changed_paths(bare_repo, sha)
            surface = classify_product_surface(paths, title)
            dedup_key = f"pr:{pr_num}" if pr_num is not None else f"sha:{sha}"
            if dedup_key not in entries_by_key:
                entries_by_key[dedup_key] = ChangeEntry(
                    group="rox",
                    repo_slug=repo_slug,
                    pr_number=pr_num,
                    pr_url=pr_url,
                    commit_sha=sha,
                    raw_title=title,
                    surface=surface,
                )

    if extra_pr and extra_pr.get("number"):
        pnum = int(extra_pr["number"])
        key = f"pr:{pnum}"
        if key not in entries_by_key:
            title = str(extra_pr.get("title") or f"Ежедневная синхронизация #{pnum}")
            entries_by_key[key] = ChangeEntry(
                group="rox",
                repo_slug=repo_slug,
                pr_number=pnum,
                pr_url=str(extra_pr.get("html_url") or f"https://github.com/{repo_slug}/pull/{pnum}"),
                commit_sha=str(extra_pr.get("sha") or new_target_sha),
                raw_title=title,
                surface=classify_product_surface(extra_pr.get("paths") or [], title),
            )

    return list(entries_by_key.values())


def collect_upstream_entries(
    bare_repo: Path,
    upstream_slug: str,
    prev_upstream_sha: str,
    new_upstream_sha: str,
    github_token: str | None = None,
) -> list[ChangeEntry]:
    """Collect Group 2 (Upstream / macro-inc/macro) merged PRs in `prev_upstream_sha..new_upstream_sha`."""
    if not prev_upstream_sha or prev_upstream_sha == new_upstream_sha:
        return []

    res = subprocess.run(
        ["git", "--no-pager", "-C", str(bare_repo), "log", "--first-parent", "--format=%H%x09%s", f"{prev_upstream_sha}..{new_upstream_sha}"],
        capture_output=True,
        text=True,
    )
    entries_by_key: dict[str, ChangeEntry] = {}
    for line in res.stdout.splitlines():
        if "\t" not in line:
            continue
        sha, subj = line.split("\t", 1)
        pr_num: int | None = None
        m_sq = PR_SUFFIX_RE.search(subj)
        m_mg = MERGE_PR_RE.search(subj)
        if m_sq:
            pr_num = int(m_sq.group(1))
        elif m_mg:
            pr_num = int(m_mg.group(1))
        elif github_token:
            try:
                prs = _github_get(f"https://api.github.com/repos/{upstream_slug}/commits/{sha}/pulls", github_token)
                if isinstance(prs, list) and prs:
                    pr_num = int(prs[0]["number"])
            except Exception:
                pass

        pr_url = (
            f"https://github.com/{upstream_slug}/pull/{pr_num}"
            if pr_num is not None
            else f"https://github.com/{upstream_slug}/commit/{sha}"
        )
        paths = _git_changed_paths(bare_repo, sha)
        surface = classify_product_surface(paths, subj)
        key = f"pr:{pr_num}" if pr_num is not None else f"sha:{sha}"
        if key not in entries_by_key:
            entries_by_key[key] = ChangeEntry(
                group="upstream",
                repo_slug=upstream_slug,
                pr_number=pr_num,
                pr_url=pr_url,
                commit_sha=sha,
                raw_title=subj,
                surface=surface,
            )
    return list(entries_by_key.values())


def render_changelog_ru(
    *,
    date_tag: str,
    version_tag: str,
    rox_entries: list[ChangeEntry],
    upstream_entries: list[ChangeEntry],
    target_sha: str,
    upstream_sha: str,
) -> tuple[str, str]:
    """Return `(markdown_text, slack_mrkdwn_text)` strictly in Russian with two groups and product surfaces."""

    def group_by_surface(items: list[ChangeEntry]) -> dict[str, list[ChangeEntry]]:
        grouped: dict[str, list[ChangeEntry]] = defaultdict(list)
        for it in items:
            grouped[it.surface].append(it)
        return grouped

    rox_by_surf = group_by_surface(rox_entries)
    up_by_surf = group_by_surface(upstream_entries)

    # 1. Standard Markdown (GitHub Release & docs/changelogs/YYYY-MM-DD.md)
    md: list[str] = [
        f"# Журнал обновлений Rox · {date_tag} (`{version_tag}`)",
        "",
        f"- **Версия ствола `main`:** `{target_sha[:10]}`",
        f"- **Синхронизированная точка Upstream:** `{upstream_sha[:10]}`",
        "",
        "## 1. Наши изменения (Rox)",
        "",
    ]
    if not rox_entries:
        md.append("- В этом суточном цикле новых собственных пул-реквестов вне синхронизации не вливалось.")
        md.append("")
    else:
        for surf in PRODUCT_SURFACES_ORDER:
            bucket = rox_by_surf.get(surf)
            if not bucket:
                continue
            md.append(f"### {surf}")
            for e in bucket:
                label = f"PR #{e.pr_number}" if e.pr_number is not None else f"`{e.commit_sha[:8]}`"
                md.append(f"- {e.summary_ru} ([{label}]({e.pr_url}))")
            md.append("")

    md.append("## 2. Синхронизированные обновления из Upstream")
    md.append("")
    if not upstream_entries:
        md.append("- Новых изменений в оригинальном репозитории с момента предыдущей синхронизации не поступало.")
        md.append("")
    else:
        for surf in PRODUCT_SURFACES_ORDER:
            bucket = up_by_surf.get(surf)
            if not bucket:
                continue
            md.append(f"### {surf}")
            for e in bucket:
                label = f"PR #{e.pr_number}" if e.pr_number is not None else f"`{e.commit_sha[:8]}`"
                md.append(f"- {e.summary_ru} ([{label}]({e.pr_url}))")
            md.append("")

    # 2. Slack mrkdwn
    sl: list[str] = [
        f"📦 *Журнал обновлений Rox · {date_tag}* (`{version_tag}`)",
        f"_Ствол `main`: `{target_sha[:10]}` · База синхронизации: `{upstream_sha[:10]}`_",
        "",
        "🚀 *1. Наши изменения (Rox)*",
    ]
    if not rox_entries:
        sl.append("• Новых собственных пул-реквестов за прошедшие сутки не поступало.")
    else:
        for surf in PRODUCT_SURFACES_ORDER:
            bucket = rox_by_surf.get(surf)
            if not bucket:
                continue
            sl.append(f"\n*{surf}*")
            for e in bucket:
                label = f"PR #{e.pr_number}" if e.pr_number is not None else e.commit_sha[:8]
                sl.append(f"• {e.summary_ru} (<{e.pr_url}|{label}>)")

    sl.append("")
    sl.append("🔄 *2. Синхронизированные обновления из Upstream*")
    if not upstream_entries:
        sl.append("• Новых пул-реквестов из upstream за этот цикл не поступало.")
    else:
        for surf in PRODUCT_SURFACES_ORDER:
            bucket = up_by_surf.get(surf)
            if not bucket:
                continue
            sl.append(f"\n*{surf}*")
            for e in bucket:
                label = f"PR #{e.pr_number}" if e.pr_number is not None else e.commit_sha[:8]
                sl.append(f"• {e.summary_ru} (<{e.pr_url}|{label}>)")

    return "\n".join(md).rstrip() + "\n", "\n".join(sl).rstrip()
