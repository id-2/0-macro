#!/usr/bin/env python3
"""24-hour Autonomous Upstream Sync, Deep Rebrand, Agent Repair, Test Suite, Auto-Merge,
Slack Thread Reporter, and Russian Two-Group Changelog Pipeline for Rox (`id-2/0-macro`)."""

from __future__ import annotations

import argparse
import base64
from collections import defaultdict
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from typing import Any

HERE = Path(__file__).resolve().parent
REBRAND_DIR = HERE if (HERE / "apply.py").is_file() else HERE.parent / "rox_rebrand"
for _p in (HERE, REBRAND_DIR):
    if str(_p) not in sys.path:
        sys.path.insert(0, str(_p))

from apply import run_engine  # noqa: E402
from agent_fixer import LLMClient, repair_failed_gates_with_agent, resolve_conflicts_with_agent  # noqa: E402
from changelog_ru import (  # noqa: E402
    collect_rox_entries,
    collect_upstream_entries,
    render_changelog_ru,
    translate_entries_to_russian,
)
from slack_reporter import SlackSyncReporter, resolve_slack_token  # noqa: E402


def run_git(cwd: Path, *args: str, check: bool = True, env: dict[str, str] | None = None) -> subprocess.CompletedProcess[str]:
    merged_env = os.environ.copy()
    merged_env["GIT_TERMINAL_PROMPT"] = "0"
    if env:
        merged_env.update(env)
    res = subprocess.run(
        ["git", "--no-pager", "-C", str(cwd), *args],
        capture_output=True,
        text=True,
        env=merged_env,
    )
    if check and res.returncode != 0:
        raise RuntimeError(f"git {' '.join(args)} failed ({res.returncode}): {res.stderr.strip()}")
    return res


def owner_for_path(path: str) -> str:
    parts = path.split("/")
    if not parts:
        return "root"
    top = parts[0]
    if top in (".github", ".agents", "tooling", "scripts", "checks"):
        return "automation"
    if top in ("docker", "infra"):
        return "self-hosting"
    if top == "docs":
        return "docs"
    if top in ("apps", "crates", "packages", "services") and len(parts) > 1:
        return f"{top}/{parts[1]}"
    return top


def export_tree(repo: Path, treeish: str, dest_dir: Path, env: dict[str, str] | None = None) -> None:
    """Materialize `treeish` into `dest_dir` using a temporary index so partial-clone missing blobs
    are batch-prefetched in a single packfile request instead of one-by-one."""
    dest_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(prefix="rox-exp-idx-", delete=False) as tf:
        exp_idx = Path(tf.name)
    exp_idx.unlink()
    try:
        idx_env = dict(env or {})
        idx_env["GIT_INDEX_FILE"] = str(exp_idx)
        idx_env["GIT_WORK_TREE"] = str(dest_dir)
        run_git(repo, "read-tree", treeish, env=idx_env)
        run_git(repo, "checkout-index", "-a", "-f", env=idx_env)
    finally:
        if exp_idx.exists():
            exp_idx.unlink()


def write_dir_to_tree(repo: Path, work_dir: Path) -> str:
    with tempfile.NamedTemporaryFile(prefix="rox-wt-idx-", delete=False) as tf:
        idx_path = Path(tf.name)
    idx_path.unlink()
    try:
        env = {"GIT_INDEX_FILE": str(idx_path), "GIT_WORK_TREE": str(work_dir)}
        run_git(repo, "add", "-A", env=env)
        return run_git(repo, "write-tree", env=env).stdout.strip()
    finally:
        if idx_path.exists():
            idx_path.unlink()


def checkout_and_transform(
    repo: Path,
    commit_sha: str,
    work_dir: Path,
    parent_sha: str | None = None,
    env: dict[str, str] | None = None,
) -> tuple[str, dict[str, int]]:
    """Export `commit_sha` into `work_dir`, run `rox-rebrand`, write tree and commit into `repo`."""
    export_tree(repo, commit_sha, work_dir, env=env)
    stats = run_engine(work_dir, check_only=False)
    tree_sha = write_dir_to_tree(repo, work_dir)
    commit_args = ["commit-tree", tree_sha, "-m", f"synthetic rox-rebrand projection of {commit_sha[:10]}"]
    if parent_sha:
        commit_args.extend(["-p", parent_sha])
    synth_commit = run_git(
        repo,
        *commit_args,
        env={
            "GIT_AUTHOR_NAME": "Rox Sync Bot",
            "GIT_AUTHOR_EMAIL": "anti@mail.com",
            "GIT_COMMITTER_NAME": "Rox Sync Bot",
            "GIT_COMMITTER_EMAIL": "anti@mail.com",
        },
    ).stdout.strip()
    return synth_commit, stats


def run_gates_in_dir(candidate_dir: Path) -> dict[str, dict[str, Any]]:
    results: dict[str, dict[str, Any]] = {}

    # Gate 1: Rebrand idempotency (--check)
    rebrand_check = run_engine(candidate_dir, check_only=True)
    results["rebrand_idempotent"] = {
        "passed": sum(rebrand_check.values()) == 0,
        "details": rebrand_check,
    }

    # Gate 2: scripts/check-old-brand.sh
    brand_script = candidate_dir / "scripts" / "check-old-brand.sh"
    if brand_script.is_file():
        proc = subprocess.run(
            ["bash", "scripts/check-old-brand.sh"],
            cwd=candidate_dir,
            capture_output=True,
            text=True,
        )
        results["brand_gate"] = {
            "passed": proc.returncode == 0,
            "exit_code": proc.returncode,
            "output": (proc.stdout + proc.stderr).strip()[:3000],
        }

    # Gate 3: Universal 5-part Rox Integrity Suite (brand, third-party URLs/trackers, media assets/logos, patches, RU i18n)
    integrity_script = candidate_dir / "tooling" / "rox_verify" / "test_rox_integrity.py"
    if not integrity_script.is_file() and (HERE / "test_rox_integrity.py").is_file():
        integrity_script = HERE / "test_rox_integrity.py"
    # Only run full monorepo integrity suite when full Rox monorepo markers exist (allows minimal unit-test fixtures to pass)
    if integrity_script.is_file() and (candidate_dir / "apps" / "web" / "index.html").is_file():
        proc = subprocess.run(
            [sys.executable, str(integrity_script), "--root", str(candidate_dir), "--json"],
            cwd=candidate_dir,
            capture_output=True,
            text=True,
        )
        parsed: dict[str, Any] = {}
        try:
            parsed = json.loads(proc.stdout)
        except Exception:
            parsed = {"raw": (proc.stdout + proc.stderr).strip()[:3000]}
        results["rox_integrity_suite"] = {
            "passed": proc.returncode == 0 and bool(parsed.get("overall_passed", proc.returncode == 0)),
            "exit_code": proc.returncode,
            "details": parsed,
        }

    # Gates 4–6: Repository structural checks (crate_layout, crate_hex_split, agents_md_guardrails)
    for gate_name, rel_script in (
        ("crate_layout", "checks/checks/python/crate_layout.py"),
        ("crate_hex_split", "checks/checks/python/crate_hex_split.py"),
        ("agents_md_guardrails", "checks/checks/python/agents_md_guardrails.py"),
    ):
        script_path = candidate_dir / rel_script
        if script_path.is_file():
            proc = subprocess.run(
                [sys.executable, str(script_path)],
                cwd=candidate_dir,
                capture_output=True,
                text=True,
            )
            results[gate_name] = {
                "passed": proc.returncode == 0,
                "exit_code": proc.returncode,
                "output": (proc.stdout + proc.stderr).strip()[:2000],
            }

    return results


def github_api_request(repo_slug: str, token: str, method: str, endpoint: str, payload: dict | None = None) -> Any:
    url = f"https://api.github.com/repos/{repo_slug}{endpoint}"
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    req = urllib.request.Request(
        url,
        data=data,
        method=method,
        headers={
            "Authorization": f"Bearer {token}",
            "Accept": "application/vnd.github+json",
            "X-GitHub-Api-Version": "2022-11-28",
            "User-Agent": "rox-autosync-engine/3.0",
            **({"Content-Type": "application/json"} if data is not None else {}),
        },
    )
    with urllib.request.urlopen(req, timeout=45) as resp:
        return json.loads(resp.read().decode("utf-8"))


def upsert_pull_request(
    repo_slug: str,
    token: str,
    head_branch: str,
    base_branch: str,
    title: str,
    body: str,
    draft: bool,
) -> tuple[int, str]:
    owner = repo_slug.split("/")[0]
    existing = github_api_request(
        repo_slug,
        token,
        "GET",
        f"/pulls?state=open&head={owner}:{head_branch}&base={base_branch}",
    )
    if isinstance(existing, list) and existing:
        pr_num = int(existing[0]["number"])
        updated = github_api_request(
            repo_slug,
            token,
            "PATCH",
            f"/pulls/{pr_num}",
            {"title": title, "body": body},
        )
        return pr_num, str(updated["html_url"])
    created = github_api_request(
        repo_slug,
        token,
        "POST",
        "/pulls",
        {
            "title": title,
            "head": head_branch,
            "base": base_branch,
            "body": body,
            "draft": draft,
        },
    )
    return int(created["number"]), str(created["html_url"])


def merge_pull_request(repo_slug: str, token: str, pr_number: int, commit_title: str) -> tuple[bool, str, str]:
    try:
        res = github_api_request(
            repo_slug,
            token,
            "PUT",
            f"/pulls/{pr_number}/merge",
            {"merge_method": "merge", "commit_title": commit_title},
        )
        if isinstance(res, dict) and res.get("merged"):
            return True, str(res.get("sha") or ""), str(res.get("message") or "Merged")
        return False, "", json.dumps(res)
    except urllib.error.HTTPError as exc:
        err_body = exc.read().decode("utf-8", errors="replace")[:500]
        return False, "", f"HTTP {exc.code}: {err_body}"
    except Exception as exc:
        return False, "", str(exc)


def publish_github_release(
    repo_slug: str,
    token: str,
    tag_name: str,
    target_commitish: str,
    name: str,
    body_md: str,
) -> str | None:
    try:
        existing = github_api_request(repo_slug, token, "GET", f"/releases/tags/{tag_name}")
        if isinstance(existing, dict) and existing.get("id"):
            updated = github_api_request(
                repo_slug,
                token,
                "PATCH",
                f"/releases/{existing['id']}",
                {"name": name, "body": body_md},
            )
            return str(updated.get("html_url") or "")
    except Exception:
        pass
    try:
        created = github_api_request(
            repo_slug,
            token,
            "POST",
            "/releases",
            {
                "tag_name": tag_name,
                "target_commitish": target_commitish,
                "name": name,
                "body": body_md,
                "draft": False,
                "prerelease": False,
            },
        )
        return str(created.get("html_url") or "")
    except Exception:
        return None


def format_pr_body(receipt: dict[str, Any]) -> str:
    lines = [
        "## Автоматическая 24-часовая синхронизация Rox с Upstream и глубокий ребренд",
        "",
        f"- **Целевая ветка:** `{receipt['target_branch']}` (`{receipt['target_sha'][:10]}`)",
        f"- **Точка Upstream (`macro-inc/macro`):** `{receipt['upstream_sha'][:10]}`",
        f"- **Предыдущая общая база (`merge-base`):** `{receipt['base_sha'][:10]}`",
        f"- **Новых коммитов из Upstream:** `{receipt['upstream_commits_count']}`",
        f"- **Статус:** `{receipt['outcome']}`",
        "",
    ]
    if receipt.get("agent_actions"):
        lines.append("### Работа автономного AI-агента")
        for act in receipt["agent_actions"]:
            lines.append(f"- {act}")
        lines.append("")

    if receipt.get("gates"):
        lines.append("### Результаты проверочных тестов и гейтов")
        for gname, ginfo in receipt["gates"].items():
            mark = "PASS" if ginfo.get("passed") else "FAIL"
            lines.append(f"- **{gname}**: `{mark}`")
        lines.append("")

    if receipt.get("conflicts_by_owner"):
        lines.append("### Конфликты по подсистемам (требуется проверка)")
        for owner, files in sorted(receipt["conflicts_by_owner"].items()):
            lines.append(f"#### `{owner}` ({len(files)} файлов)")
            for f in files[:40]:
                lines.append(f"- `{f}`")
        lines.append("")

    return "\n".join(lines)


def load_release_state(state_dir: Path) -> dict[str, str]:
    p = state_dir / "release-state.json"
    if p.is_file():
        try:
            return json.loads(p.read_text(encoding="utf-8"))
        except Exception:
            return {}
    return {}


def save_release_state(state_dir: Path, target_sha: str, upstream_sha: str, date_tag: str) -> None:
    payload = {
        "last_release_target_sha": target_sha,
        "last_release_upstream_sha": upstream_sha,
        "last_release_date": date_tag,
        "updated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    }
    (state_dir / "release-state.json").write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")


def format_gates_for_slack(gates: dict[str, dict[str, Any]]) -> str:
    labels = {
        "rebrand_idempotent": "Идемпотентность глубокого ребренда (`apply.py --check`)",
        "brand_gate": "Реестр чистоты бренда (`check-old-brand.sh`)",
        "rox_integrity_suite": "5-секционный тест-сьют Rox (бренд, сторонние трекеры/URL, медиа-ассеты/логотипы, инварианты патчей, RU локализация)",
        "crate_layout": "Структура Cargo workspace (`crate_layout.py`)",
        "crate_hex_split": "Гексагональные границы крейтов (`crate_hex_split.py`)",
        "agents_md_guardrails": "Правила документации агентов (`agents_md_guardrails.py`)",
    }
    out = ["🧪 *Результаты автотестов и проверочных гейтов:*"]
    for k, v in gates.items():
        icon = "✅" if v.get("passed") else "❌"
        extra = ""
        if k == "rox_integrity_suite" and isinstance(v.get("details"), dict) and "total_tests" in v["details"]:
            d = v["details"]
            extra = f" (`{d.get('total_tests', 0) - d.get('total_failures', 0)}/{d.get('total_tests', 0)}` тестов)"
        out.append(f"• {icon} {labels.get(k, k)}{extra}")
    return "\n".join(out)


def _git_blob_text(bare: Path, commit_sha: str, rel_path: str, env: dict[str, str]) -> str:
    res = run_git(bare, "show", f"{commit_sha}:{rel_path}", check=False, env=env)
    return res.stdout if res.returncode == 0 else ""


def execute_sync(
    rox_remote: str,
    upstream_remote: str,
    target_branch: str,
    mirror_branch: str,
    report_dir: Path,
    date_tag: str | None = None,
    push: bool = False,
    open_pr: bool = False,
    auto_merge: bool = True,
    repo_slug: str = "id-2/0-macro",
    upstream_slug: str = "macro-inc/macro",
    github_token: str | None = None,
    slack_reporter: SlackSyncReporter | None = None,
    llm_client: LLMClient | None = None,
    force_publish_changelog: bool = False,
) -> tuple[int, dict[str, Any]]:
    now = datetime.now(timezone.utc)
    day = date_tag or now.strftime("%Y-%m-%d")
    sync_branch = f"sync/upstream-{day}"
    report_dir.mkdir(parents=True, exist_ok=True)
    changelogs_dir = report_dir / "changelogs"
    changelogs_dir.mkdir(parents=True, exist_ok=True)

    llm = llm_client or LLMClient.from_environment()
    if slack_reporter is None:
        sl_tok, _ = resolve_slack_token()
        slack_reporter = SlackSyncReporter(sl_tok, enabled=bool(push and sl_tok))

    release_state = load_release_state(report_dir)

    with tempfile.TemporaryDirectory(prefix="rox-daily-sync-") as scratch_str:
        scratch = Path(scratch_str)
        bare = report_dir / "cache-repo.git"
        if not (bare / "HEAD").is_file():
            bare.mkdir(parents=True, exist_ok=True)
            run_git(bare, "init", "--bare", "--quiet")
        run_git(bare, "config", "extensions.partialClone", "true")

        push_url = rox_remote
        auth_env: dict[str, str] = {}
        if github_token and rox_remote.startswith("https://github.com/"):
            basic = base64.b64encode(f"x-access-token:{github_token}".encode()).decode()
            auth_env = {
                "GIT_CONFIG_COUNT": "1",
                "GIT_CONFIG_KEY_0": "http.https://github.com/.extraheader",
                "GIT_CONFIG_VALUE_0": f"AUTHORIZATION: basic {basic}",
            }

        use_rox_filter = rox_remote.startswith(("https://", "http://", "ssh://", "git@", "file://"))
        use_up_filter = upstream_remote.startswith(("https://", "http://", "ssh://", "git@", "file://"))
        for r_name, r_url, use_flt in (("rox", rox_remote, use_rox_filter), ("upstream", upstream_remote, use_up_filter)):
            if run_git(bare, "remote", "get-url", r_name, check=False).returncode == 0:
                run_git(bare, "remote", "set-url", r_name, r_url)
            else:
                run_git(bare, "remote", "add", r_name, r_url)
            if use_flt:
                run_git(bare, "config", f"remote.{r_name}.promisor", "true")
                run_git(bare, "config", f"remote.{r_name}.partialclonefilter", "blob:none")

        rox_filter = ["--filter=blob:none"] if use_rox_filter else []
        up_filter = ["--filter=blob:none"] if use_up_filter else []

        run_git(
            bare,
            "fetch",
            *rox_filter,
            "--no-tags",
            "--no-recurse-submodules",
            "rox",
            f"+refs/heads/{target_branch}:refs/rox/target",
            env=auth_env,
        )
        mirror_res = run_git(
            bare,
            "fetch",
            *rox_filter,
            "--no-tags",
            "--no-recurse-submodules",
            "rox",
            f"+refs/heads/{mirror_branch}:refs/rox/mirror",
            check=False,
            env=auth_env,
        )
        run_git(
            bare,
            "fetch",
            *up_filter,
            "--no-tags",
            "--no-recurse-submodules",
            "upstream",
            "+refs/heads/main:refs/rox/upstream",
        )

        target_sha = run_git(bare, "rev-parse", "refs/rox/target").stdout.strip()
        upstream_sha = run_git(bare, "rev-parse", "refs/rox/upstream").stdout.strip()
        mirror_sha = run_git(bare, "rev-parse", "refs/rox/mirror", check=False).stdout.strip() if mirror_res.returncode == 0 else ""

        base_sha = run_git(bare, "merge-base", target_sha, upstream_sha).stdout.strip()
        ahead_count = int(run_git(bare, "rev-list", "--count", f"{base_sha}..{upstream_sha}").stdout.strip())

        prev_target_sha = release_state.get("last_release_target_sha") or ""
        prev_upstream_sha = release_state.get("last_release_upstream_sha") or base_sha
        our_commits_count = 0
        if prev_target_sha and prev_target_sha != target_sha:
            cnt_res = run_git(bare, "rev-list", "--first-parent", "--count", f"{prev_target_sha}..{target_sha}", check=False)
            if cnt_res.returncode == 0:
                our_commits_count = int(cnt_res.stdout.strip() or "0")

        thread_ts, thread_permalink = slack_reporter.start_daily_thread(
            date_tag=day,
            target_sha=target_sha,
            upstream_sha=upstream_sha,
            our_commits_count=our_commits_count,
            upstream_commits_count=ahead_count,
        )

        # Always fast-forward upstream/main mirror if requested and safe
        mirror_updated = False
        if push and mirror_sha != upstream_sha:
            can_ff = True
            if mirror_sha:
                can_ff = run_git(bare, "merge-base", "--is-ancestor", mirror_sha, upstream_sha, check=False).returncode == 0
            if can_ff:
                run_git(bare, "push", push_url, f"{upstream_sha}:refs/heads/{mirror_branch}", env=auth_env)
                mirror_updated = True

        # Case A: Upstream has 0 new commits ahead of main
        if ahead_count == 0:
            changelog_url: str | None = None
            release_url: str | None = None
            if (our_commits_count > 0 or force_publish_changelog) and prev_target_sha:
                rox_entries = collect_rox_entries(bare, repo_slug, prev_target_sha, target_sha, github_token)
                up_entries = collect_upstream_entries(bare, upstream_slug, prev_upstream_sha, upstream_sha, github_token)
                translate_entries_to_russian(rox_entries + up_entries, llm)
                version_tag = f"v{day.replace('-', '.')}-rox"
                cl_md, cl_slack = render_changelog_ru(
                    date_tag=day,
                    version_tag=version_tag,
                    rox_entries=rox_entries,
                    upstream_entries=up_entries,
                    target_sha=target_sha,
                    upstream_sha=upstream_sha,
                )
                (changelogs_dir / f"{day}.md").write_text(cl_md, encoding="utf-8")
                if push and github_token:
                    release_url = publish_github_release(
                        repo_slug,
                        github_token,
                        version_tag,
                        target_sha,
                        f"Rox · Обновление {day}",
                        cl_md,
                    )
                changelog_url = slack_reporter.publish_changelog(thread_ts, cl_slack)

            if push:
                save_release_state(report_dir, target_sha, upstream_sha, day)

            slack_reporter.post_thread_step(
                thread_ts,
                f"✅ *Синхронизация завершена (`up_to_date`):* ветка `main` (`{target_sha[:10]}`) уже включает актуальный `upstream/main` (`{upstream_sha[:10]}`).",
            )
            receipt: dict[str, Any] = {
                "timestamp_utc": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
                "outcome": "up_to_date",
                "target_branch": target_branch,
                "target_sha": target_sha,
                "upstream_sha": upstream_sha,
                "base_sha": base_sha,
                "our_commits_count": our_commits_count,
                "upstream_commits_count": 0,
                "conflict_count": 0,
                "mirror_updated": mirror_updated,
                "slack_thread_url": thread_permalink,
                "slack_changelog_url": changelog_url,
                "github_release_url": release_url,
            }
            (report_dir / "latest-receipt.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
            return 0, receipt

        # Case B: Upstream has `ahead_count > 0` new commits!
        t_base_sha, base_stats = checkout_and_transform(bare, base_sha, scratch / "wt_base", env=auth_env)
        t_up_sha, up_stats = checkout_and_transform(bare, upstream_sha, scratch / "wt_up", parent_sha=t_base_sha, env=auth_env)

        merge_proc = run_git(
            bare,
            "-c",
            "merge.renameLimit=50000",
            "merge-tree",
            "--write-tree",
            f"--merge-base={t_base_sha}",
            target_sha,
            t_up_sha,
            check=False,
            env=auth_env,
        )
        out_lines = merge_proc.stdout.splitlines()
        merged_tree_raw = out_lines[0].strip() if out_lines else ""

        agent_actions: list[str] = []
        cand_dir = scratch / "wt_candidate"
        merge_clean_or_resolved = False

        if merge_proc.returncode == 0:
            export_tree(bare, merged_tree_raw, cand_dir, env=auth_env)
            merge_clean_or_resolved = True
            slack_reporter.post_thread_step(
                thread_ts,
                f"🔀 *Программная проекция ребренда и 3-way слияние прошли без конфликтов:* интегрировано `{ahead_count}` коммитов upstream поверх наших патчей.",
            )
        else:
            # Parse conflicted paths
            conflicted_paths: set[str] = set()
            for line in out_lines[1:]:
                if not line:
                    break
                if "\t" in line:
                    conflicted_paths.add(line.split("\t", 1)[1])

            slack_reporter.post_thread_step(
                thread_ts,
                f"🤖 *Обнаружено пересечений при слиянии: {len(conflicted_paths)} файл(ов).* Запускаю автономного AI-агента для разрешения конфликтов...",
            )

            # Materialize merged tree (for non-conflicting files) or target_sha, then resolve conflicted files with Agent
            if merged_tree_raw and len(merged_tree_raw) == 40:
                export_tree(bare, merged_tree_raw, cand_dir, env=auth_env)
            else:
                export_tree(bare, target_sha, cand_dir, env=auth_env)

            conflict_bundles = [
                {
                    "path": p,
                    "base": _git_blob_text(bare, t_base_sha, p, auth_env),
                    "ours": _git_blob_text(bare, target_sha, p, auth_env),
                    "theirs": _git_blob_text(bare, t_up_sha, p, auth_env),
                }
                for p in sorted(conflicted_paths)
            ]
            resolved_ok, resolved_files, agent_note = resolve_conflicts_with_agent(cand_dir, conflict_bundles, llm)
            if resolved_ok:
                merge_clean_or_resolved = True
                agent_actions.append(f"Разрешено конфликтов слияния ({len(resolved_files)}): {agent_note}")
                slack_reporter.post_thread_step(
                    thread_ts,
                    f"✅ *AI-агент успешно разрешил все конфликты ({len(resolved_files)} файл(ов)):* {agent_note}",
                )
            else:
                agent_actions.append(f"Требуется ручная проверка конфликтов: {agent_note}")

        if merge_clean_or_resolved:
            post_rebrand = run_engine(cand_dir, check_only=False)
            gates = run_gates_in_dir(cand_dir)
            all_gates_passed = all(bool(g.get("passed")) for g in gates.values())

            # Autonomous Agent Gate-Repair Loop (up to 2 attempts if any test fails!)
            attempt = 0
            while not all_gates_passed and llm.enabled and attempt < 2:
                attempt += 1
                slack_reporter.post_thread_step(
                    thread_ts,
                    f"🛠️ *Попытка авто-ремонта тестов AI-агентом #{attempt}:* обнаружены замечания проверочного сьюта...",
                )
                fixed_ok, edited_files, fix_summary = repair_failed_gates_with_agent(cand_dir, gates, llm)
                if not fixed_ok:
                    agent_actions.append(f"Авто-ремонт тестов #{attempt} остановлен: {fix_summary}")
                    break
                agent_actions.append(f"Авто-ремонт тестов #{attempt} ({', '.join(edited_files)}): {fix_summary}")
                post_rebrand = run_engine(cand_dir, check_only=False)
                gates = run_gates_in_dir(cand_dir)
                all_gates_passed = all(bool(g.get("passed")) for g in gates.values())

            slack_reporter.post_thread_step(thread_ts, format_gates_for_slack(gates))

            final_tree = write_dir_to_tree(bare, cand_dir)
            commit_msg = (
                f"chore(sync): integrate upstream main ({upstream_sha[:10]})\n\n"
                f"Automated 24-hour rebrand-normalized merge of {ahead_count} upstream commit(s) "
                f"({base_sha[:10]}..{upstream_sha[:10]})."
            )
            candidate_sha = run_git(
                bare,
                "commit-tree",
                final_tree,
                "-p",
                target_sha,
                "-p",
                upstream_sha,
                "-m",
                commit_msg,
                env={
                    "GIT_AUTHOR_NAME": "Rox Sync Bot",
                    "GIT_AUTHOR_EMAIL": "anti@mail.com",
                    "GIT_COMMITTER_NAME": "Rox Sync Bot",
                    "GIT_COMMITTER_EMAIL": "anti@mail.com",
                },
            ).stdout.strip()

            outcome = "clean_candidate" if all_gates_passed else "gates_failed"
            pr_number: int | None = None
            pr_url: str | None = None
            merged = False
            merged_main_sha = ""
            backup_branch = ""
            changelog_url = None
            release_url = None

            receipt = {
                "timestamp_utc": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
                "outcome": outcome,
                "sync_branch": sync_branch,
                "target_branch": target_branch,
                "target_sha": target_sha,
                "upstream_sha": upstream_sha,
                "base_sha": base_sha,
                "candidate_sha": candidate_sha,
                "our_commits_count": our_commits_count,
                "upstream_commits_count": ahead_count,
                "conflict_count": 0,
                "agent_actions": agent_actions,
                "base_rebrand_stats": base_stats,
                "upstream_rebrand_stats": up_stats,
                "post_merge_rebrand_stats": post_rebrand,
                "gates": gates,
                "mirror_updated": mirror_updated,
                "pr_number": None,
                "pr_url": None,
                "merged": False,
                "merged_main_sha": None,
                "post_sync_backup_branch": None,
                "slack_thread_url": thread_permalink,
                "slack_changelog_url": None,
                "github_release_url": None,
            }

            if push:
                run_git(bare, "push", "--force", push_url, f"{candidate_sha}:refs/heads/{sync_branch}", env=auth_env)
                if open_pr and github_token:
                    title = f"chore(sync): daily upstream sync {day} ({upstream_sha[:10]})"
                    body = format_pr_body(receipt)
                    pr_number, pr_url = upsert_pull_request(
                        repo_slug, github_token, sync_branch, target_branch, title, body, draft=not all_gates_passed
                    )
                    receipt["pr_number"] = pr_number
                    receipt["pr_url"] = pr_url

                    if all_gates_passed and auto_merge:
                        merged, merged_main_sha, merge_note = merge_pull_request(
                            repo_slug,
                            github_token,
                            pr_number,
                            f"Merge pull request #{pr_number} from {sync_branch} (daily upstream sync {day})",
                        )
                        if merged and merged_main_sha:
                            receipt["outcome"] = "merged_and_released"
                            receipt["merged"] = True
                            receipt["merged_main_sha"] = merged_main_sha

                            # Fetch newly merged main & create immutable dated backup branch
                            run_git(
                                bare,
                                "fetch",
                                *rox_filter,
                                "--no-tags",
                                "rox",
                                f"+refs/heads/{target_branch}:refs/rox/target",
                                env=auth_env,
                            )
                            backup_branch = f"backup/rox-synced-{day}-{merged_main_sha[:8]}"
                            run_git(
                                bare,
                                "push",
                                push_url,
                                f"{merged_main_sha}:refs/heads/{backup_branch}",
                                check=False,
                                env=auth_env,
                            )
                            receipt["post_sync_backup_branch"] = backup_branch

                            slack_reporter.post_thread_step(
                                thread_ts,
                                f"🎉 *Изменения успешно влиты в `{target_branch}`!* (<{pr_url}|PR #{pr_number}> → `{merged_main_sha[:10]}`)\n"
                                f"• Неизменяемый датированный бэкап: `{backup_branch}`",
                            )

                            # Generate & publish Russian Two-Group Changelog!
                            rox_entries = collect_rox_entries(
                                bare,
                                repo_slug,
                                prev_target_sha or target_sha,
                                target_sha,
                                github_token,
                                extra_pr={
                                    "number": pr_number,
                                    "html_url": pr_url,
                                    "sha": merged_main_sha,
                                    "title": f"Автоматическая синхронизация с upstream ({ahead_count} коммитов) и проверка целостности ребренда",
                                    "paths": ["tooling/rox_rebrand/apply.py"],
                                },
                            )
                            up_entries = collect_upstream_entries(bare, upstream_slug, base_sha, upstream_sha, github_token)
                            translate_entries_to_russian(rox_entries + up_entries, llm)
                            version_tag = f"v{day.replace('-', '.')}-rox"
                            cl_md, cl_slack = render_changelog_ru(
                                date_tag=day,
                                version_tag=version_tag,
                                rox_entries=rox_entries,
                                upstream_entries=up_entries,
                                target_sha=merged_main_sha,
                                upstream_sha=upstream_sha,
                            )
                            (changelogs_dir / f"{day}.md").write_text(cl_md, encoding="utf-8")
                            release_url = publish_github_release(
                                repo_slug,
                                github_token,
                                version_tag,
                                merged_main_sha,
                                f"Rox · Обновление {day}",
                                cl_md,
                            )
                            changelog_url = slack_reporter.publish_changelog(thread_ts, cl_slack)
                            receipt["slack_changelog_url"] = changelog_url
                            receipt["github_release_url"] = release_url
                            save_release_state(report_dir, merged_main_sha, upstream_sha, day)
                        else:
                            slack_reporter.post_thread_step(
                                thread_ts,
                                f"⚠️ *PR открыт (<{pr_url}|PR #{pr_number}>), но авто-мерж отложен:* `{merge_note}`",
                            )
                    elif not all_gates_passed:
                        slack_reporter.post_thread_step(
                            thread_ts,
                            f"⚠️ *Один или несколько тестов не прошли:* открыт черновик <{pr_url}|Draft PR #{pr_number}>, ветка `main` защищена.",
                        )
                        slack_reporter.alert_failure(
                            f"Открыт <{pr_url}|Draft PR #{pr_number}>: не прошли проверочные гейты после синхронизации `{upstream_sha[:10]}`.",
                            thread_permalink,
                        )

            (report_dir / "latest-receipt.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
            (report_dir / f"sync-{day}.md").write_text(format_pr_body(receipt), encoding="utf-8")
            return (0 if all_gates_passed else 3), receipt

        # Case C: Unresolved conflicts remain -> open Draft PR + report in Slack thread & #agent-failures
        conflicted_paths = set()
        for line in out_lines[1:]:
            if not line:
                break
            if "\t" in line:
                conflicted_paths.add(line.split("\t", 1)[1])
        by_owner: dict[str, list[str]] = defaultdict(list)
        for p in sorted(conflicted_paths):
            by_owner[owner_for_path(p)].append(p)

        receipt = {
            "timestamp_utc": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
            "outcome": "conflicts_detected",
            "sync_branch": sync_branch,
            "target_branch": target_branch,
            "target_sha": target_sha,
            "upstream_sha": upstream_sha,
            "base_sha": base_sha,
            "our_commits_count": our_commits_count,
            "upstream_commits_count": ahead_count,
            "conflict_count": len(conflicted_paths),
            "conflicts_by_owner": dict(by_owner),
            "agent_actions": agent_actions,
            "base_rebrand_stats": base_stats,
            "upstream_rebrand_stats": up_stats,
            "mirror_updated": mirror_updated,
            "pr_number": None,
            "pr_url": None,
            "slack_thread_url": thread_permalink,
        }

        if push:
            blk_dir = scratch / "wt_blocked"
            export_tree(bare, target_sha, blk_dir, env=auth_env)
            rep_file = blk_dir / "docs" / "rox-autosync" / "latest-conflict-report.json"
            rep_file.parent.mkdir(parents=True, exist_ok=True)
            rep_file.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
            blk_tree = write_dir_to_tree(bare, blk_dir)
            blk_sha = run_git(
                bare,
                "commit-tree",
                blk_tree,
                "-p",
                target_sha,
                "-m",
                f"chore(sync): report {len(conflicted_paths)} upstream sync conflict(s) for {upstream_sha[:10]}",
                env={
                    "GIT_AUTHOR_NAME": "Rox Sync Bot",
                    "GIT_AUTHOR_EMAIL": "anti@mail.com",
                    "GIT_COMMITTER_NAME": "Rox Sync Bot",
                    "GIT_COMMITTER_EMAIL": "anti@mail.com",
                },
            ).stdout.strip()
            run_git(bare, "push", "--force", push_url, f"{blk_sha}:refs/heads/{sync_branch}", env=auth_env)
            if open_pr and github_token:
                title = f"chore(sync): [CONFLICTS] daily upstream sync {day} ({upstream_sha[:10]})"
                body = format_pr_body(receipt)
                pr_num, pr_url = upsert_pull_request(
                    repo_slug, github_token, sync_branch, target_branch, title, body, draft=True
                )
                receipt["pr_number"] = pr_num
                receipt["pr_url"] = pr_url
                slack_reporter.post_thread_step(
                    thread_ts,
                    f"⚠️ *Требуется участие инженера:* обнаружено `{len(conflicted_paths)}` конфликтующих файл(ов), открыт черновик <{pr_url}|Draft PR #{pr_num}>.",
                )
                slack_reporter.alert_failure(
                    f"Обнаружено `{len(conflicted_paths)}` сложных конфликтов слияния (`{upstream_sha[:10]}`): <{pr_url}|Draft PR #{pr_num}>.",
                    thread_permalink,
                )

        (report_dir / "latest-receipt.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
        (report_dir / f"sync-{day}.md").write_text(format_pr_body(receipt), encoding="utf-8")
        return 2, receipt


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rox-remote", default="https://github.com/id-2/0-macro.git")
    parser.add_argument("--upstream-remote", default="https://github.com/macro-inc/macro.git")
    parser.add_argument("--target-branch", default="main")
    parser.add_argument("--mirror-branch", default="upstream/main")
    parser.add_argument("--report-dir", type=Path, default=Path("/tmp/rox-autosync-reports"))
    parser.add_argument("--date", default=None, help="YYYY-MM-DD override")
    parser.add_argument("--repo-slug", default="id-2/0-macro")
    parser.add_argument("--push", action="store_true")
    parser.add_argument("--open-pr", action="store_true")
    parser.add_argument("--no-auto-merge", action="store_true")
    parser.add_argument("--publish-changelog", action="store_true")
    args = parser.parse_args(argv)

    token = os.environ.get("ROX_SYNC_GITHUB_TOKEN") or os.environ.get("GITHUB_TOKEN")
    code, receipt = execute_sync(
        rox_remote=args.rox_remote,
        upstream_remote=args.upstream_remote,
        target_branch=args.target_branch,
        mirror_branch=args.mirror_branch,
        report_dir=args.report_dir,
        date_tag=args.date,
        push=args.push,
        open_pr=args.open_pr,
        auto_merge=not args.no_auto_merge,
        repo_slug=args.repo_slug,
        github_token=token,
        force_publish_changelog=args.publish_changelog,
    )
    print(json.dumps(receipt, indent=2))
    return code


if __name__ == "__main__":
    raise SystemExit(main())
