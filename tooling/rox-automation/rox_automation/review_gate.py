"""Fail-closed evidence that one pull request head was reviewed and passed its required checks."""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import time
from dataclasses import asdict, dataclass
from typing import Any, Optional

from .github_client import GitHubClient

CI_STATUS_CONTEXT = "CI gate"
PRIVACY_CHECK_NAME = "PR text has no personal or support-channel details"
ACTIONS_APP_SLUG = "github-actions"
ACTIONS_LOGIN = "github-actions[bot]"
DECISIVE_REVIEW_STATES = ("APPROVED", "CHANGES_REQUESTED", "DISMISSED")
REPOSITORY_WRITERS = ("OWNER", "MEMBER", "COLLABORATOR")
HOLD_LABEL = "needs-human"
FULL_SHA = re.compile(r"[0-9a-f]{40}")


@dataclass(frozen=True)
class CheckReceipt:
    name: str
    head_sha: str
    result: str
    completed_at: Optional[str]
    url: Optional[str]


@dataclass(frozen=True)
class GateReceipt:
    """What GitHub reported for one exact head. Any blocker means the PR may not progress."""

    pr_number: int
    head_sha: str
    head_ref: str
    merged: bool
    merge_sha: Optional[str]
    checks: tuple[CheckReceipt, ...]
    approved_by: tuple[str, ...]
    blockers: tuple[str, ...]
    observed_at: float

    @property
    def passed(self) -> bool:
        return not self.blockers

    def to_json(self) -> str:
        return json.dumps({"passed": self.passed, **asdict(self)}, sort_keys=True)


def _login(raw: dict[str, Any]) -> str:
    return str((raw.get("user") or {}).get("login") or "").lower()


def _on_hold(pull: dict[str, Any]) -> bool:
    return HOLD_LABEL in {str(label.get("name")).lower() for label in pull.get("labels") or []}


def _identity(pull: dict[str, Any]) -> tuple[Any, ...]:
    """The fields that must not change while the evidence is being read."""
    return (
        pull["head"]["sha"],
        pull["base"]["ref"],
        pull.get("state"),
        pull.get("draft"),
        pull.get("merged"),
        pull.get("merged_at"),
        pull.get("title"),
        pull.get("body"),
        _on_hold(pull),
    )


def _pull_blockers(
    pull: dict[str, Any], repo: str, base: str, expected_head: str | None
) -> list[str]:
    blockers = []
    head_sha = pull["head"]["sha"]
    head_repo = (pull["head"].get("repo") or {}).get("full_name") or ""
    base_repo = (pull["base"].get("repo") or {}).get("full_name") or ""

    if not FULL_SHA.fullmatch(head_sha):
        blockers.append("invalid_head_sha")
    if expected_head is not None and head_sha != expected_head:
        blockers.append("head_changed")
    if head_repo.lower() != repo.lower() or base_repo.lower() != repo.lower():
        blockers.append("foreign_repository")
    if pull["base"]["ref"] != base:
        blockers.append("different_base_branch")
    if _on_hold(pull):
        blockers.append("needs_human")
    if pull.get("draft") is not False:
        blockers.append("draft")

    if pull.get("merged") is True:
        if not pull.get("merged_at") or not FULL_SHA.fullmatch(
            pull.get("merge_commit_sha") or ""
        ):
            blockers.append("merge_not_confirmed")
    elif pull.get("state") != "open":
        blockers.append("closed_without_merge")
    return blockers


def _ci_receipt(github: GitHubClient, sha: str, cutoff: str | None) -> CheckReceipt:
    statuses = [
        status
        for status in github.list_statuses(sha)
        if status.get("context") == CI_STATUS_CONTEXT
        and (cutoff is None or status["created_at"] <= cutoff)
    ]
    if not statuses:
        return CheckReceipt(CI_STATUS_CONTEXT, sha, "missing", None, None)

    # GitHub lists statuses newest first. A job named "CI gate" is a check run, not this status.
    newest = statuses[0]
    creator = (newest.get("creator") or {}).get("login")
    result = newest["state"] if creator == ACTIONS_LOGIN else "untrusted_creator"
    completed_at = None if newest["state"] == "pending" else newest["created_at"]
    return CheckReceipt(
        CI_STATUS_CONTEXT, sha, result, completed_at, newest.get("target_url")
    )


def _privacy_receipt(
    github: GitHubClient, sha: str, cutoff: str | None
) -> CheckReceipt:
    page = github.list_check_runs(sha, PRIVACY_CHECK_NAME)
    runs = [
        run
        for run in page["check_runs"]
        if run.get("name") == PRIVACY_CHECK_NAME
        and (run.get("app") or {}).get("slug") == ACTIONS_APP_SLUG
        and run.get("head_sha") == sha
    ]
    if page["total_count"] > len(page["check_runs"]):
        return CheckReceipt(PRIVACY_CHECK_NAME, sha, "too_many_runs", None, None)
    if not runs:
        return CheckReceipt(PRIVACY_CHECK_NAME, sha, "missing", None, None)

    # Editing the PR text starts another run on the same head, so only the newest one counts.
    # A run that started after the merge may cover an edit made before it: it can block, never pass.
    late = [run for run in runs if cutoff is not None and (run.get("started_at") or "") > cutoff]
    late_failures = [run for run in late if run.get("conclusion") != "success"]
    in_time = [run for run in runs if run not in late]
    if not late_failures and not in_time:
        return CheckReceipt(PRIVACY_CHECK_NAME, sha, "missing", None, None)
    newest = max(late_failures or in_time, key=lambda run: run["id"])
    completed_at = newest.get("completed_at")
    result = (
        newest.get("conclusion")
        if newest.get("status") == "completed"
        else newest.get("status")
    )
    if result == "success" and (
        not completed_at or (cutoff is not None and completed_at > cutoff)
    ):
        result = "completed_after_merge" if completed_at else "completion_not_confirmed"
    return CheckReceipt(
        PRIVACY_CHECK_NAME, sha, str(result), completed_at, newest.get("details_url")
    )


def _review_result(
    reviews: list[dict[str, Any]],
    *,
    head_sha: str,
    author: str,
    reviewers: tuple[str, ...],
    cutoff: str | None,
) -> tuple[tuple[str, ...], list[str]]:
    """Take each person's newest decisive review; comments never change an earlier decision."""
    latest: dict[str, dict[str, Any]] = {}
    for review in reviews:
        if review.get("state") not in DECISIVE_REVIEW_STATES:
            continue
        if cutoff is not None and (review.get("submitted_at") or "") > cutoff:
            continue
        latest[_login(review)] = review

    allowed = {login.lower() for login in reviewers} - {author, ""}
    approvals = {
        login: review
        for login, review in latest.items()
        if review["state"] == "APPROVED" and login in allowed
    }
    current = tuple(
        sorted(
            login
            for login, review in approvals.items()
            if review.get("commit_id") == head_sha
        )
    )
    changes_requested = any(
        review["state"] == "CHANGES_REQUESTED"
        and (login in allowed or review.get("author_association") in REPOSITORY_WRITERS)
        for login, review in latest.items()
    )

    blockers = []
    if changes_requested:
        blockers.append("changes_requested")
    if not current:
        blockers.append("stale_review" if approvals else "no_independent_approval")
    return current, blockers


def evaluate(
    github: GitHubClient,
    pr_number: int,
    *,
    reviewers: tuple[str, ...],
    base: str = "main",
    expected_head: str | None = None,
) -> GateReceipt:
    """Read the current head and everything that must have passed on it.

    For a merged PR only evidence that existed at the merge can pass it. A privacy run that
    started later still blocks unless it succeeds, because it may cover an earlier edit.
    """
    pull = github.get_pull_request(pr_number)
    head_sha = pull["head"]["sha"]
    cutoff = pull.get("merged_at") if pull.get("merged") is True else None
    blockers = _pull_blockers(pull, github.repo, base, expected_head)

    checks = (
        _ci_receipt(github, head_sha, cutoff),
        _privacy_receipt(github, head_sha, cutoff),
    )
    blockers += [
        f"check:{check.name}:{check.result}"
        for check in checks
        if check.result != "success"
    ]

    approved_by, review_blockers = _review_result(
        github.list_reviews(pr_number),
        head_sha=head_sha,
        author=_login(pull),
        reviewers=reviewers,
        cutoff=cutoff,
    )
    blockers += review_blockers

    # A push or merge during these reads would pair one head's evidence with another.
    if _identity(github.get_pull_request(pr_number)) != _identity(pull):
        blockers.append("changed_while_reading")

    return GateReceipt(
        pr_number=pr_number,
        head_sha=head_sha,
        head_ref=pull["head"]["ref"],
        merged=pull.get("merged") is True,
        merge_sha=pull.get("merge_commit_sha") if pull.get("merged") is True else None,
        checks=checks,
        approved_by=approved_by,
        blockers=tuple(blockers),
        observed_at=time.time(),
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Print the gate receipt of one PR; exit 0 only when it may progress."
    )
    parser.add_argument("--repo", default="id-2/0-macro")
    parser.add_argument("--pr", required=True, type=int)
    parser.add_argument(
        "--head", help="full SHA the caller reviewed; any other current head blocks"
    )
    parser.add_argument(
        "--reviewer",
        action="append",
        default=[],
        help="login whose approval counts; repeatable",
    )
    args = parser.parse_args(argv)

    github = GitHubClient(args.repo, os.environ.get("GITHUB_TOKEN", ""))
    try:
        receipt = evaluate(
            github, args.pr, reviewers=tuple(args.reviewer), expected_head=args.head
        )
    except (RuntimeError, OSError, KeyError, TypeError, ValueError) as exc:
        # An unreadable answer is never a pass. The response itself may hold private text.
        print(
            json.dumps(
                {
                    "passed": False,
                    "pr_number": args.pr,
                    "blockers": [f"unreadable:{type(exc).__name__}"],
                }
            )
        )
        return 1
    print(receipt.to_json())
    return 0 if receipt.passed else 1


if __name__ == "__main__":
    sys.exit(main())
