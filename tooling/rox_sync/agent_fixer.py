#!/usr/bin/env python3
"""Autonomous LLM Agent conflict resolver and test-failure repairer for ROX 24-hour sync."""

from __future__ import annotations

import json
import os
from pathlib import Path
import re
import urllib.error
import urllib.request
from typing import Any

DEFAULT_LLM_ENV_FILE = Path("/etc/rox-autosync/llm.env")
CONFLICT_MARKER_RE = re.compile(r"(?m)^(?:<{7}|={7}|>{7})(?:\s|$)")


def load_env_file(path: Path) -> dict[str, str]:
    out: dict[str, str] = {}
    if not path.is_file():
        return out
    try:
        for raw_line in path.read_text(encoding="utf-8").splitlines():
            line = raw_line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            if line.startswith("export "):
                line = line[len("export "):].strip()
            k, v = line.split("=", 1)
            k = k.strip()
            v = v.strip().strip('"').strip("'")
            if k and v:
                out[k] = v
    except PermissionError:
        pass
    return out


def safe_relpath(root: Path, rel_path: str) -> Path:
    if not rel_path or rel_path.startswith("/") or ".." in Path(rel_path).parts:
        raise ValueError(f"Rejected unsafe relative path: {rel_path}")
    if ".git" in Path(rel_path).parts:
        raise ValueError(f"Rejected .git write: {rel_path}")
    resolved = (root / rel_path).resolve()
    base = root.resolve()
    if base not in resolved.parents and resolved != base:
        raise ValueError(f"Path escapes candidate root: {rel_path}")
    return resolved


class LLMClient:
    """Zero-dependency LLM client supporting Anthropic Messages API and OpenAI-compatible Chat Completions."""

    def __init__(
        self,
        *,
        provider: str,
        api_base: str,
        api_key: str,
        model: str,
        source: str,
    ) -> None:
        self.provider = provider  # "anthropic" | "openai" | "disabled"
        self.api_base = api_base.rstrip("/")
        self.api_key = api_key
        self.model = model
        self.source = source

    @property
    def enabled(self) -> bool:
        return self.provider in ("anthropic", "openai") and bool(self.api_key)

    @classmethod
    def from_environment(cls, env_file: Path = DEFAULT_LLM_ENV_FILE) -> "LLMClient":
        cred_dir = os.environ.get("CREDENTIALS_DIRECTORY", "").strip()
        active_file = env_file
        if cred_dir and (Path(cred_dir) / "llm_env").is_file():
            active_file = Path(cred_dir) / "llm_env"
        merged = load_env_file(active_file)
        merged.update({k: v for k, v in os.environ.items() if v})

        # 1. Explicit ROX_LLM_API_BASE + ROX_LLM_API_KEY (OpenAI-compatible / OmniRoute)
        if merged.get("ROX_LLM_API_KEY") and merged.get("ROX_LLM_API_BASE"):
            src = f"file:{env_file}" if env_file.is_file() and "ROX_LLM_API_KEY" not in os.environ else "env:ROX_LLM_API_KEY"
            return cls(
                provider="openai",
                api_base=merged["ROX_LLM_API_BASE"],
                api_key=merged["ROX_LLM_API_KEY"],
                model=merged.get("ROX_LLM_MODEL", "anthropic/claude-sonnet-4.5"),
                source=src,
            )

        # 2. Anthropic Messages API (ANTHROPIC_API_KEY)
        if merged.get("ANTHROPIC_API_KEY"):
            src = f"file:{env_file}" if env_file.is_file() and "ANTHROPIC_API_KEY" not in os.environ else "env:ANTHROPIC_API_KEY"
            return cls(
                provider="anthropic",
                api_base=merged.get("ANTHROPIC_API_BASE", "https://api.anthropic.com"),
                api_key=merged["ANTHROPIC_API_KEY"],
                model=merged.get("ROX_ANTHROPIC_MODEL", "claude-sonnet-4-5"),
                source=src,
            )

        # 3. OpenRouter fallback (OPENROUTER_API_KEY or JEV_FALLBACK_OPENROUTER_API_KEY)
        or_key = merged.get("OPENROUTER_API_KEY") or merged.get("JEV_FALLBACK_OPENROUTER_API_KEY")
        if or_key:
            return cls(
                provider="openai",
                api_base="https://openrouter.ai/api/v1",
                api_key=or_key,
                model=merged.get("ROX_LLM_MODEL", "google/gemini-2.5-flash"),
                source="openrouter",
            )

        return cls(provider="disabled", api_base="", api_key="", model="", source="missing")

    def complete_json(self, system_prompt: str, user_prompt: str, *, max_tokens: int = 8192) -> dict[str, Any]:
        if not self.enabled:
            raise RuntimeError("LLMClient is not configured")

        if self.provider == "anthropic":
            payload = json.dumps(
                {
                    "model": self.model,
                    "max_tokens": max_tokens,
                    "temperature": 0.1,
                    "system": system_prompt,
                    "messages": [{"role": "user", "content": user_prompt}],
                }
            ).encode("utf-8")
            req = urllib.request.Request(
                f"{self.api_base}/v1/messages",
                data=payload,
                headers={
                    "x-api-key": self.api_key,
                    "anthropic-version": "2023-06-01",
                    "Content-Type": "application/json",
                    "User-Agent": "rox-sync-agent/3.0",
                },
                method="POST",
            )
            with urllib.request.urlopen(req, timeout=180) as resp:
                data = json.loads(resp.read().decode("utf-8"))
            blocks = data.get("content") or []
            text = "".join(b.get("text", "") for b in blocks if isinstance(b, dict)).strip()
        else:
            payload = json.dumps(
                {
                    "model": self.model,
                    "temperature": 0.1,
                    "max_tokens": max_tokens,
                    "messages": [
                        {"role": "system", "content": system_prompt},
                        {"role": "user", "content": user_prompt},
                    ],
                }
            ).encode("utf-8")
            req = urllib.request.Request(
                f"{self.api_base}/chat/completions",
                data=payload,
                headers={
                    "Authorization": f"Bearer {self.api_key}",
                    "Content-Type": "application/json",
                    "User-Agent": "rox-sync-agent/3.0",
                },
                method="POST",
            )
            with urllib.request.urlopen(req, timeout=180) as resp:
                data = json.loads(resp.read().decode("utf-8"))
            text = str(data["choices"][0]["message"]["content"]).strip()

        if text.startswith("```"):
            text = re.sub(r"^```(?:json)?\s*", "", text)
            text = re.sub(r"\s*```$", "", text)
        start = text.find("{")
        end = text.rfind("}")
        if start != -1 and end > start:
            text = text[start : end + 1]
        return json.loads(text)


ROX_AGENT_SYSTEM_PROMPT = (
    "You are the autonomous Rox Synchronization & Rebrand Architect maintaining github.com/id-2/0-macro "
    "(a deep-rebranded fork of macro-inc/macro).\n"
    "Non-negotiable invariants:\n"
    "1. Preserve ALL Rox subsystems (Rox Account RX-00..RX-15, UserProvider::Rox, 50 Extensions + acting_session_id, "
    "Enterprise audit, S3/GDrive gateway, -v2 ProductKey feature-flag suffixes, Russian UI & locales, canonical sign-in).\n"
    "2. Integrate new upstream logic cleanly while translating any old Macro brand, @macro-inc/* scope, macro.com domain, "
    "legacy logo asset (macro-favicon.svg, macro-email-logo.png), or desktop title to Rox / @rox-one/* / rox.one / rox-mark.png.\n"
    "3. Never re-introduce third-party Macro Inc. tracker IDs (G-52HPEL3FTV, AW-11035820781, GTM-M58X7PJ8, 639142540393286).\n"
    "4. Never touch historical PostgreSQL table/column names (macro_user, macro_user_id, MacroPrompt) or .sql migrations.\n"
    "5. Always return strictly valid JSON matching the requested schema."
)


def resolve_conflicts_with_agent(
    candidate_dir: Path,
    conflicts: list[dict[str, str]],
    llm: LLMClient,
    *,
    max_files: int = 12,
) -> tuple[bool, list[str], str]:
    """Attempt to resolve 3-way merge conflicts file-by-file using the configured LLM Agent.
    Each item in `conflicts` has keys: `path`, `base`, `ours`, `theirs`."""
    if not llm.enabled:
        return False, [], "LLM-агент не настроен (отсутствует ключ в /etc/rox-autosync/llm.env)"
    if len(conflicts) > max_files:
        return False, [], f"Слишком много конфликтующих файлов ({len(conflicts)} > лимита авто-разрешения {max_files})"

    resolved_paths: list[str] = []
    notes: list[str] = []
    for item in conflicts:
        rel = item["path"]
        base_txt = item.get("base", "")
        ours_txt = item.get("ours", "")
        theirs_txt = item.get("theirs", "")
        if max(len(base_txt), len(ours_txt), len(theirs_txt)) > 48_000:
            return False, resolved_paths, f"Файл `{rel}` слишком велик для безопасного одношагового авто-мержа"

        prompt = (
            f"Resolve the 3-way merge conflict for `{rel}`.\n"
            "Keep both Rox's customizations (OURS) and Upstream's new functionality (THEIRS, already rebrand-projected).\n"
            "Return ONLY JSON:\n"
            '{"can_resolve": true|false, "summary_ru": "краткое описание решения на русском", "resolved_content": "full merged file text"}\n\n'
            f"=== BASE (projected) ===\n{base_txt}\n\n"
            f"=== OURS (Rox main) ===\n{ours_txt}\n\n"
            f"=== THEIRS (Upstream projected) ===\n{theirs_txt}\n"
        )
        try:
            plan = llm.complete_json(ROX_AGENT_SYSTEM_PROMPT, prompt)
        except Exception as exc:
            return False, resolved_paths, f"Ошибка вызова LLM-агента на `{rel}`: {exc}"

        if not plan.get("can_resolve"):
            return False, resolved_paths, f"Агент запросил ручную проверку `{rel}`: {plan.get('summary_ru', 'неоднозначный конфликт')}"
        content = str(plan.get("resolved_content") or "")
        if not content.strip() or CONFLICT_MARKER_RE.search(content):
            return False, resolved_paths, f"Агент вернул пустой файл или маркеры конфликта в `{rel}`"

        dst = safe_relpath(candidate_dir, rel)
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_text(content, encoding="utf-8")
        resolved_paths.append(rel)
        notes.append(f"`{rel}`: {plan.get('summary_ru', 'конфликт разрешён')}")

    return True, resolved_paths, "; ".join(notes)


def repair_failed_gates_with_agent(
    candidate_dir: Path,
    gates_report: dict[str, dict[str, Any]],
    llm: LLMClient,
) -> tuple[bool, list[str], str]:
    """Inspect failing verification gates/tests and apply minimal Agent repairs inside `candidate_dir`."""
    if not llm.enabled:
        return False, [], "LLM-агент не настроен"

    failing_blob = json.dumps(
        {k: v for k, v in gates_report.items() if not v.get("passed")},
        ensure_ascii=False,
        indent=2,
    )[:12_000]

    # Extract candidate relative paths mentioned in failure output
    candidate_paths: list[str] = []
    seen: set[str] = set()
    for match in re.findall(r"([A-Za-z0-9_./-]+\.(?:rs|ts|tsx|js|json|html|md|yml|yaml|svg|plist|nsh|cfg|py))", failing_blob):
        if match in seen or len(candidate_paths) >= 6:
            continue
        try:
            p = safe_relpath(candidate_dir, match)
            if p.is_file() and p.stat().st_size <= 48_000:
                seen.add(match)
                candidate_paths.append(match)
        except Exception:
            continue

    snapshots = "\n\n".join(
        f"=== FILE: {rel} ===\n{(candidate_dir / rel).read_text(encoding='utf-8', errors='replace')}"
        for rel in candidate_paths
    )
    prompt = (
        "One or more Rox post-merge verification tests failed. Produce minimal, exact file edits to fix every failure.\n"
        "Return ONLY JSON:\n"
        "{\n"
        '  "can_fix": true|false,\n'
        '  "summary_ru": "краткое описание исправления на русском",\n'
        '  "edits": [{"path": "relative/path", "action": "write"|"delete", "content": "full file content if write"}]\n'
        "}\n\n"
        f"FAILING GATES REPORT:\n{failing_blob}\n\n"
        f"CURRENT FILE SNAPSHOTS:\n{snapshots}"
    )
    try:
        plan = llm.complete_json(ROX_AGENT_SYSTEM_PROMPT, prompt)
    except Exception as exc:
        return False, [], f"Ошибка вызова LLM-агента при ремонте тестов: {exc}"

    if not plan.get("can_fix"):
        return False, [], str(plan.get("summary_ru") or "Агент не смог автоматически устранить ошибку тестов")

    edits = plan.get("edits") or []
    if not edits:
        return False, [], "Агент не предложил правок файлов"

    edited_paths: list[str] = []
    for ed in edits:
        rel = str(ed.get("path") or "")
        target = safe_relpath(candidate_dir, rel)
        if ed.get("action") == "delete":
            if target.is_file():
                target.unlink()
                edited_paths.append(rel)
        else:
            content = str(ed.get("content") or "")
            if CONFLICT_MARKER_RE.search(content):
                return False, edited_paths, f"Отклонена правка с маркерами конфликта в `{rel}`"
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(content, encoding="utf-8")
            edited_paths.append(rel)

    return bool(edited_paths), edited_paths, str(plan.get("summary_ru") or "Правки применены агентом")
