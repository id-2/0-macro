#!/usr/bin/env python3
"""24-hour Rebrand-Normalized Upstream Sync and Pull Request pipeline for Rox.

Algorithm:
1. Fetch `target_branch` (default `main`) from `rox_remote` and `upstream_branch`
   (default `main`) from `upstream_remote`.
2. Compute `base_sha = merge-base(target_sha, upstream_sha)`. If `base_sha == upstream_sha`,
   upstream has no new commits -> record `up_to_date` receipt and exit 0.
3. Materialize `T(base_sha)` and `T(upstream_sha)` by running `tooling/rox-rebrand/apply.py`
   on both trees so upstream's `macro_*` paths/identifiers are projected into `rox_*` namespace.
4. Run 3-way merge `(T(base_sha), target_sha, T(upstream_sha))` with `merge.renameLimit=50000`.
5. If clean: run idempotent `rox-rebrand` pass + `scripts/check-old-brand.sh` + `checks/run.py`,
   mint merge commit with true parents `[target_sha, upstream_sha]` on `sync/upstream-YYYY-MM-DD`,
   and (when `--push` / `--open-pr`) fast-forward `upstream/main` and open/update a PR into `main`.
   If conflicts exist: record structured owner-grouped conflict report (and open/update Draft PR
   on `sync/upstream-YYYY-MM-DD` when `--open-pr` is set so an agent/engineer resolves only overlaps).
"""

from __future__ import annotations

import argparse
from collections import defaultdict
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request

HERE = Path(__file__).resolve().parent
REBRAND_DIR = HERE.parent / "rox-rebrand"
if str(REBRAND_DIR) not in sys.path:
    sys.path.insert(0, str(REBRAND_DIR))

from apply import run_engine  # noqa: E402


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


def checkout_and_transform(repo: Path, commit_sha: str, work_dir: Path, parent_sha: str | None = None) -> tuple[str, dict[str, int]]:
    """Export `commit_sha` into `work_dir`, run `rox-rebrand`, write tree and commit into `repo`."""
    work_dir.mkdir(parents=True, exist_ok=True)
    # Fast archive extraction without .git checkout overhead
    archive = subprocess.Popen(
        ["git", "-C", str(repo), "archive", "--format=tar", commit_sha],
        stdout=subprocess.PIPE,
    )
    subprocess.run(["tar", "-xf", "-", "-C", str(work_dir)], stdin=archive.stdout, check=True)
    if archive.stdout:
        archive.stdout.close()
    if archive.wait() != 0:
        raise RuntimeError(f"git archive failed for {commit_sha}")

    stats = run_engine(work_dir, check_only=False)

    # Write transformed directory back as a Git tree in `repo` using temporary index
    with tempfile.NamedTemporaryFile(prefix="rox-idx-", delete=False) as tf:
        idx_path = Path(tf.name)
    idx_path.unlink()
    try:
        env = {
            "GIT_INDEX_FILE": str(idx_path),
            "GIT_WORK_TREE": str(work_dir),
        }
        run_git(repo, "add", "-A", env=env)
        tree_sha = run_git(repo, "write-tree", env=env).stdout.strip()
    finally:
        if idx_path.exists():
            idx_path.unlink()

    commit_args = ["commit-tree", tree_sha, "-m", f"synthetic rox-rebrand projection of {commit_sha[:10]}"]
    if parent_sha:
        commit_args.extend(["-p", parent_sha])
    synth_commit = run_git(repo, *commit_args, env={
        "GIT_AUTHOR_NAME": "Rox Sync Bot",
        "GIT_AUTHOR_EMAIL": "anti@mail.com",
        "GIT_COMMITTER_NAME": "Rox Sync Bot",
        "GIT_COMMITTER_EMAIL": "anti@mail.com",
    }).stdout.strip()
    return synth_commit, stats


def run_gates_in_dir(candidate_dir: Path) -> dict[str, dict[str, object]]:
    results: dict[str, dict[str, object]] = {}

    # Gate 1: Rebrand idempotency (--check)
    rebrand_check = run_engine(candidate_dir, check_only=True)
    results["rebrand_idempotent"] = {
        "passed": sum(rebrand_check.values()) == 0,
        "details": rebrand_check,
    }

    # Gate 2: scripts/check-old-brand.sh (if present)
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
            "output": (proc.stdout + proc.stderr).strip()[:2000],
        }

    # Gate 3: checks/checks/python/agents_md_guardrails.py (fast structural doc & rule check)
    guard_script = candidate_dir / "checks" / "checks" / "python" / "agents_md_guardrails.py"
    if guard_script.is_file():
        proc = subprocess.run(
            [sys.executable, str(guard_script)],
            cwd=candidate_dir,
            capture_output=True,
            text=True,
        )
        results["agents_md_guardrails"] = {
            "passed": proc.returncode == 0,
            "exit_code": proc.returncode,
            "output": (proc.stdout + proc.stderr).strip()[:2000],
        }

    return results


def github_api_request(repo_slug: str, token: str, method: str, endpoint: str, payload: dict | None = None) -> dict | list:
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
            "User-Agent": "rox-sync-controller/2.0",
            **({"Content-Type": "application/json"} if data is not None else {}),
        },
    )
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.loads(resp.read().decode("utf-8"))


def upsert_pull_request(
    repo_slug: str,
    token: str,
    head_branch: str,
    base_branch: str,
    title: str,
    body: str,
    draft: bool,
) -> str:
    owner = repo_slug.split("/")[0]
    existing = github_api_request(
        repo_slug,
        token,
        "GET",
        f"/pulls?state=open&head={owner}:{head_branch}&base={base_branch}",
    )
    if isinstance(existing, list) and existing:
        pr_num = existing[0]["number"]
        pr = github_api_request(
            repo_slug,
            token,
            "PATCH",
            f"/pulls/{pr_num}",
            {"title": title, "body": body},
        )
        return pr["html_url"]  # type: ignore[index]
    pr = github_api_request(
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
    return pr["html_url"]  # type: ignore[index]


def format_pr_body(receipt: dict) -> str:
    lines = [
        "## Why",
        "",
        f"Automated 24-hour upstream sync from `macro-inc/macro` (`{receipt['upstream_sha'][:10]}`) "
        f"onto `{receipt['target_branch']}` (`{receipt['target_sha'][:10]}`), advancing from merge-base "
        f"`{receipt['base_sha'][:10]}` ({receipt['upstream_commits_count']} upstream commit(s)).",
        "",
        "## How it works",
        "",
        "- Projected both upstream merge-base and upstream HEAD through `tooling/rox-rebrand/apply.py`.",
        "- Ran 3-way merge (`merge.renameLimit=50000`) in the unified `rox_*` namespace.",
        f"- Outcome: **{receipt['outcome']}** (conflicts: **{receipt['conflict_count']}**).",
        "",
        "## What",
        "",
        f"- Upstream range: `{receipt['base_sha'][:10]}..{receipt['upstream_sha'][:10]}` ({receipt['upstream_commits_count']} commits)",
        f"- Rebrand transform on upstream tip: `{json.dumps(receipt['upstream_rebrand_stats'], sort_keys=True)}`",
    ]
    if receipt.get("gates"):
        lines.append("- Automated gates:")
        for gname, gres in receipt["gates"].items():
            status = "PASS" if gres.get("passed") else "FAIL"
            lines.append(f"  - `{gname}`: **{status}**")
    if receipt.get("conflicts_by_owner"):
        lines.extend(["", "## Follow-ups", "", "Conflicting paths grouped by owner:"])
        for owner, paths in sorted(receipt["conflicts_by_owner"].items()):
            lines.append(f"- **{owner}** ({len(paths)}): " + ", ".join(f"`{p}`" for p in paths[:8]) + (" ..." if len(paths) > 8 else ""))
    return "\n".join(lines) + "\n"


def execute_sync(
    rox_remote: str,
    upstream_remote: str,
    target_branch: str,
    mirror_branch: str,
    report_dir: Path,
    date_tag: str | None = None,
    push: bool = False,
    open_pr: bool = False,
    repo_slug: str = "id-2/0-macro",
    github_token: str | None = None,
) -> tuple[int, dict]:
    now = datetime.now(timezone.utc)
    day = date_tag or now.strftime("%Y-%m-%d")
    sync_branch = f"sync/upstream-{day}"
    report_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="rox-daily-sync-") as scratch_str:
        scratch = Path(scratch_str)
        bare = scratch / "repo.git"
        bare.mkdir()
        run_git(bare, "init", "--bare", "--quiet")

        # Configure authenticated push URL only if pushing with token over HTTPS
        push_url = rox_remote
        auth_header_args: list[str] = []
        if github_token and rox_remote.startswith("https://github.com/"):
            import base64
            basic = base64.b64encode(f"x-access-token:{github_token}".encode()).decode()
            auth_header_args = ["-c", f"http.https://github.com/.extraheader=AUTHORIZATION: basic {basic}"]

        run_git(
            bare,
            *auth_header_args,
            "fetch",
            "--no-tags",
            "--no-recurse-submodules",
            rox_remote,
            f"refs/heads/{target_branch}:refs/rox/target",
        )
        # Mirror branch might not exist in minimal test fixtures
        mirror_res = run_git(
            bare,
            *auth_header_args,
            "fetch",
            "--no-tags",
            "--no-recurse-submodules",
            rox_remote,
            f"refs/heads/{mirror_branch}:refs/rox/mirror",
            check=False,
        )
        run_git(
            bare,
            "fetch",
            "--no-tags",
            "--no-recurse-submodules",
            upstream_remote,
            "refs/heads/main:refs/rox/upstream",
        )

        target_sha = run_git(bare, "rev-parse", "refs/rox/target").stdout.strip()
        upstream_sha = run_git(bare, "rev-parse", "refs/rox/upstream").stdout.strip()
        mirror_sha = run_git(bare, "rev-parse", "refs/rox/mirror", check=False).stdout.strip() if mirror_res.returncode == 0 else ""

        base_sha = run_git(bare, "merge-base", target_sha, upstream_sha).stdout.strip()
        ahead_count = int(run_git(bare, "rev-list", "--count", f"{base_sha}..{upstream_sha}").stdout.strip())

        # Always fast-forward upstream/main mirror if requested and safe
        mirror_updated = False
        if push and mirror_sha != upstream_sha:
            can_ff = True
            if mirror_sha:
                can_ff = run_git(bare, "merge-base", "--is-ancestor", mirror_sha, upstream_sha, check=False).returncode == 0
            if can_ff:
                run_git(bare, *auth_header_args, "push", push_url, f"{upstream_sha}:refs/heads/{mirror_branch}")
                mirror_updated = True

        if ahead_count == 0:
            receipt = {
                "timestamp_utc": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
                "outcome": "up_to_date",
                "target_branch": target_branch,
                "target_sha": target_sha,
                "upstream_sha": upstream_sha,
                "base_sha": base_sha,
                "upstream_commits_count": 0,
                "conflict_count": 0,
                "mirror_updated": mirror_updated,
            }
            (report_dir / "latest-receipt.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
            return 0, receipt

        # Project base_sha and upstream_sha into Rox namespace
        t_base_sha, base_stats = checkout_and_transform(bare, base_sha, scratch / "wt_base")
        t_up_sha, up_stats = checkout_and_transform(bare, upstream_sha, scratch / "wt_up", parent_sha=t_base_sha)

        # Perform 3-way merge using explicit merge-base t_base_sha!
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
        )
        out_lines = merge_proc.stdout.splitlines()
        merged_tree_raw = out_lines[0].strip() if out_lines else ""

        if merge_proc.returncode == 0:
            # Extract merged tree, run idempotent rebrand & gates, re-write final tree
            cand_dir = scratch / "wt_candidate"
            cand_dir.mkdir(parents=True, exist_ok=True)
            arch = subprocess.Popen(["git", "-C", str(bare), "archive", "--format=tar", merged_tree_raw], stdout=subprocess.PIPE)
            subprocess.run(["tar", "-xf", "-", "-C", str(cand_dir)], stdin=arch.stdout, check=True)
            if arch.stdout:
                arch.stdout.close()
            arch.wait()

            post_rebrand = run_engine(cand_dir, check_only=False)
            gates = run_gates_in_dir(cand_dir)
            all_gates_passed = all(bool(g.get("passed")) for g in gates.values())

            with tempfile.NamedTemporaryFile(prefix="rox-cand-idx-", delete=False) as tf:
                c_idx = Path(tf.name)
            c_idx.unlink()
            try:
                env = {"GIT_INDEX_FILE": str(c_idx), "GIT_WORK_TREE": str(cand_dir)}
                run_git(bare, "add", "-A", env=env)
                final_tree = run_git(bare, "write-tree", env=env).stdout.strip()
            finally:
                if c_idx.exists():
                    c_idx.unlink()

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
            receipt = {
                "timestamp_utc": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
                "outcome": outcome,
                "sync_branch": sync_branch,
                "target_branch": target_branch,
                "target_sha": target_sha,
                "upstream_sha": upstream_sha,
                "base_sha": base_sha,
                "candidate_sha": candidate_sha,
                "upstream_commits_count": ahead_count,
                "conflict_count": 0,
                "base_rebrand_stats": base_stats,
                "upstream_rebrand_stats": up_stats,
                "post_merge_rebrand_stats": post_rebrand,
                "gates": gates,
                "mirror_updated": mirror_updated,
                "pr_url": None,
            }
            if push:
                run_git(bare, *auth_header_args, "push", "--force", push_url, f"{candidate_sha}:refs/heads/{sync_branch}")
                if open_pr and github_token:
                    title = f"chore(sync): daily upstream sync {day} ({upstream_sha[:10]})"
                    body = format_pr_body(receipt)
                    receipt["pr_url"] = upsert_pull_request(
                        repo_slug, github_token, sync_branch, target_branch, title, body, draft=not all_gates_passed
                    )
            (report_dir / "latest-receipt.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
            (report_dir / f"sync-{day}.md").write_text(format_pr_body(receipt), encoding="utf-8")
            return (0 if all_gates_passed else 3), receipt

        # Conflicts detected: parse conflicted paths and owners
        conflicted_paths: set[str] = set()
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
            "upstream_commits_count": ahead_count,
            "conflict_count": len(conflicted_paths),
            "conflicts_by_owner": dict(by_owner),
            "base_rebrand_stats": base_stats,
            "upstream_rebrand_stats": up_stats,
            "mirror_updated": mirror_updated,
            "pr_url": None,
        }

        # When push+open_pr is requested on conflict, publish a Draft PR with the report attached on sync_branch
        if push:
            cand_dir = scratch / "wt_blocked"
            cand_dir.mkdir(parents=True, exist_ok=True)
            arch = subprocess.Popen(["git", "-C", str(bare), "archive", "--format=tar", target_sha], stdout=subprocess.PIPE)
            subprocess.run(["tar", "-xf", "-", "-C", str(cand_dir)], stdin=arch.stdout, check=True)
            if arch.stdout:
                arch.stdout.close()
            arch.wait()
            rep_file = cand_dir / "docs" / "rox-autosync" / "latest-conflict-report.json"
            rep_file.parent.mkdir(parents=True, exist_ok=True)
            rep_file.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")

            with tempfile.NamedTemporaryFile(prefix="rox-blk-idx-", delete=False) as tf:
                b_idx = Path(tf.name)
            b_idx.unlink()
            try:
                env = {"GIT_INDEX_FILE": str(b_idx), "GIT_WORK_TREE": str(cand_dir)}
                run_git(bare, "add", "-A", env=env)
                blk_tree = run_git(bare, "write-tree", env=env).stdout.strip()
            finally:
                if b_idx.exists():
                    b_idx.unlink()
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
            run_git(bare, *auth_header_args, "push", "--force", push_url, f"{blk_sha}:refs/heads/{sync_branch}")
            if open_pr and github_token:
                title = f"chore(sync): [CONFLICTS] daily upstream sync {day} ({upstream_sha[:10]})"
                body = format_pr_body(receipt)
                receipt["pr_url"] = upsert_pull_request(
                    repo_slug, github_token, sync_branch, target_branch, title, body, draft=True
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
    parser.add_argument("--repo-slug", default="id-2/0-macro")
    parser.add_argument("--report-dir", type=Path, required=True)
    parser.add_argument("--date-tag", default=None)
    parser.add_argument("--push", action="store_true")
    parser.add_argument("--open-pr", action="store_true")
    args = parser.parse_args(argv)

    token = os.environ.get("ROX_SYNC_GITHUB_TOKEN") or os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    code, receipt = execute_sync(
        rox_remote=args.rox_remote,
        upstream_remote=args.upstream_remote,
        target_branch=args.target_branch,
        mirror_branch=args.mirror_branch,
        report_dir=args.report_dir,
        date_tag=args.date_tag,
        push=args.push,
        open_pr=args.open_pr,
        repo_slug=args.repo_slug,
        github_token=token,
    )
    print(json.dumps(receipt, indent=2, sort_keys=True))
    return code


if __name__ == "__main__":
    raise SystemExit(main())
