"""Review -> merge -> release -> next task: at most one step for each accepted head and merge SHA."""

from __future__ import annotations

import argparse
import fcntl
import json
import logging
import os
import shlex
import signal
import subprocess
import sys
import tempfile
import threading
import time
from contextlib import contextmanager
from dataclasses import asdict
from pathlib import Path
from typing import Any, Callable, Iterator, Optional

from .config import Config
from .github_client import GitHubClient
from .linear_client import LinearClient
from .review_gate import CI_STATUS_CONTEXT, HOLD_LABEL, PRIVACY_CHECK_NAME, GateReceipt, evaluate
from .state import AutomationStore, ReviewStep

LOG = logging.getLogger("rox_automation.review_queue")
STOP_GRACE_SECONDS = 60


@contextmanager
def release_slot(config: Config) -> Iterator[int | None]:
    """Hold the one release slot, or yield None while a release still runs.

    The release command inherits the lock, so it stays held when only the daemon dies.
    """
    with open(f"{config.db_path}.release.lock", "a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            yield None
            return
        yield lock.fileno()


def run_release_command(config: Config, receipt: GateReceipt) -> str | None:
    """Run the operator's release command once. Returns why it failed, or None when verified."""
    # The command gets the identity to release, never the daemon's credentials.
    env = {name: os.environ[name] for name in ("PATH", "HOME", "LANG") if name in os.environ}
    env.update({
        "ROX_RELEASE_SHA": receipt.merge_sha or "",
        "ROX_RELEASE_HEAD_SHA": receipt.head_sha,
        "ROX_RELEASE_PR": str(receipt.pr_number),
    })
    # A file, because a leftover child that kept a pipe open would block the read forever.
    with release_slot(config) as slot, tempfile.TemporaryFile("w+") as output:
        if slot is None:
            return "release_still_running"
        process = subprocess.Popen(
            shlex.split(config.release_cmd), env=env, stdin=subprocess.DEVNULL, stdout=output,
            stderr=subprocess.DEVNULL, start_new_session=True, pass_fds=(slot,),
        )
        try:
            process.wait(timeout=config.release_timeout_seconds)
        except subprocess.TimeoutExpired:
            # Let the release adapter stop its own children before the group is killed.
            os.killpg(process.pid, signal.SIGTERM)
            try:
                process.wait(timeout=STOP_GRACE_SECONDS)
            except subprocess.TimeoutExpired:
                pass
            # The leader can exit before its children, so kill the whole group regardless.
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            process.wait()
            return "release_timed_out"

        if process.returncode != 0:
            return f"release_exit_{process.returncode}"
        output.seek(0)
        return verification_failure(output.read(), receipt.merge_sha)


def verification_failure(output: str, merge_sha: str | None) -> str | None:
    """The last line must be the adapter's `verify` result for exactly this merge SHA."""
    lines = output.strip().splitlines()
    try:
        result = json.loads(lines[-1]) if lines else None
    except ValueError:
        result = None
    if not isinstance(result, dict):
        return "verification_missing"
    if (
        result.get("phase") != "verified"
        or result.get("publicationPhase") != "published"
    ):
        return "verification_failed"
    if (
        not merge_sha
        or result.get("sha") != merge_sha
        or result.get("servedSha") != merge_sha
    ):
        return "verification_mismatch"
    return None


class ReviewQueue:
    """Moves the one open review step forward from GitHub's current state."""

    def __init__(
        self,
        *,
        config: Config,
        store: AutomationStore,
        linear: LinearClient,
        github: GitHubClient,
        on_released: Callable[[], Any],
        run_release: Callable[
            [Config, GateReceipt], Optional[str]
        ] = run_release_command,
    ) -> None:
        self.config = config
        self.store = store
        self.linear = linear
        self.github = github
        self.on_released = on_released
        self.run_release = run_release
        self._advancing = threading.Lock()

    def concerns(self, event_name: str | None, payload: dict[str, Any]) -> bool:
        """Whether a signed webhook can change the open step's verdict."""
        repository = str((payload.get("repository") or {}).get("full_name") or "")
        if repository.lower() != self.config.github_repo.lower():
            return False
        if event_name == "status":
            return payload.get("context") == CI_STATUS_CONTEXT
        if event_name == "check_run":
            return (payload.get("check_run") or {}).get("name") == PRIVACY_CHECK_NAME
        if event_name not in ("pull_request", "pull_request_review"):
            return False
        step = self.store.open_review_step()
        return (
            step is not None
            and (payload.get("pull_request") or {}).get("number") == step.pr_number
        )

    def health(self) -> dict[str, Any] | None:
        step = self.store.open_review_step()
        if step is None:
            return None
        return {"state": step.state, "reason": step.reason, "pr_number": step.pr_number}

    def advance(self) -> str:
        """Re-read the open step and take at most one transition. Safe to repeat."""
        if not self.config.review_sequence:
            return "review_sequence_off"
        # Two overlapping reads could otherwise write an older verdict over a newer one.
        with self._advancing:
            return self._advance()

    def _advance(self) -> str:
        step = self.store.open_review_step()
        if step is None:
            return "no_open_review"
        if step.state not in ("awaiting_review", "accepted") or step.pr_number is None:
            return step.state
        if self.config.pause_autonomous_dispatch:
            return "paused"

        started = time.monotonic()
        receipt = evaluate(
            self.github,
            step.pr_number,
            reviewers=self.config.github_reviewers,
            base=self.config.default_branch,
        )
        blockers = list(receipt.blockers)
        if receipt.head_ref != step.branch_name:
            blockers.append("different_branch")
        if not blockers:
            blockers += self._task_blockers(step, merged=receipt.merged)

        if blockers:
            self.store.hold_review(step.canonical_key, ",".join(blockers))
            outcome = "review_blocked"
        elif not receipt.merged:
            accepted = self.store.accept_review(
                step.canonical_key, receipt.head_sha, receipt.to_json()
            )
            outcome = "review_accepted" if accepted else "already_accepted"
        else:
            outcome = self._start_release(step, receipt)

        LOG.info(
            "automation.review.advance pr=%d head=%s merge=%s outcome=%s blockers=%s duration_ms=%d",
            receipt.pr_number,
            receipt.head_sha,
            receipt.merge_sha,
            outcome,
            ",".join(blockers),
            (time.monotonic() - started) * 1000,
        )
        return outcome

    def _task_blockers(self, step: ReviewStep, *, merged: bool) -> list[str]:
        """A hold set after the PR opened still stops the merge and the release."""
        task = self.store.find_task_by_key(step.canonical_key)
        if task is None:
            return ["task_missing"]
        if task.github_issue_number is not None:
            github_issue = self.github.get_issue(task.github_issue_number)
            issue_labels = {name.lower() for name in github_issue.labels}
            if issue_labels & {HOLD_LABEL, self.config.linear_needs_human_label.lower()}:
                return ["task_needs_human"]
            # As in the worker, a one-way mirror does not grant or revoke Linear approval.
            if task.source == "github":
                if "ready-for-agent" not in issue_labels:
                    return ["task_approval_withdrawn"]
                # The merge itself may close the issue.
                if github_issue.state != "open" and not merged:
                    return ["task_closed"]
        if task.linear_issue_id is None:
            return []

        issue = self.linear.get_issue(task.linear_issue_id)
        if issue is None or issue.archived_at:
            return ["task_archived_or_missing"]
        if (
            self.config.linear_project_id
            and issue.project_id != self.config.linear_project_id
        ):
            return ["task_in_different_project"]
        # Its state may move past "unstarted" once the PR is open, but not to "canceled".
        if issue.state_type == "canceled":
            return ["task_canceled"]
        labels = {name.lower() for name in issue.label_names}
        if self.config.linear_needs_human_label.lower() in labels:
            return ["task_needs_human"]
        if self.config.linear_ready_label.lower() not in labels:
            return ["task_approval_withdrawn"]
        return []

    def _start_release(self, step: ReviewStep, receipt: GateReceipt) -> str:
        assert receipt.merge_sha is not None
        if not self.store.claim_release(
            step.canonical_key, receipt.head_sha, receipt.merge_sha, receipt.to_json()
        ):
            return "release_already_claimed"
        threading.Thread(
            target=self._release,
            args=(step.canonical_key, receipt),
            name="release-step",
            daemon=True,
        ).start()
        return "release_started"

    def _release(self, canonical_key: str, receipt: GateReceipt) -> None:
        assert receipt.merge_sha is not None
        started = time.monotonic()
        try:
            failure = self.run_release(self.config, receipt)
        except Exception as exc:
            failure = f"release_error_{type(exc).__name__}"
        self.store.finish_release(canonical_key, receipt.merge_sha, failure)
        LOG.log(
            logging.WARNING if failure else logging.INFO,
            "automation.review.release pr=%d merge=%s result=%s duration_ms=%d",
            receipt.pr_number,
            receipt.merge_sha,
            failure or "verified",
            (time.monotonic() - started) * 1000,
        )
        if failure:
            return
        try:
            self.on_released()
        except Exception:
            LOG.warning("Next task dispatch failed; the reconciler retries it")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Inspect the review step that holds the queue, or dismiss it."
    )
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("status")
    dismiss = commands.add_parser(
        "dismiss", help="go on to the next task without releasing this one"
    )
    dismiss.add_argument(
        "--task", required=True, help="canonical_key printed by status"
    )
    dismiss.add_argument("--reason", required=True)
    args = parser.parse_args(argv)

    # A held step must stay inspectable while the reviewer or release settings are broken.
    config = Config.from_env({**os.environ, "ROX_REVIEW_SEQUENCE": "false"})
    if not Path(config.db_path).is_file():
        # Opening a wrong path would create an empty database that reads as a free queue.
        parser.error("no automation database; set ROX_AUTO_DB_PATH to the daemon's file")
    store = AutomationStore(config.db_path)
    try:
        if args.command == "dismiss":
            with release_slot(config) as slot:
                dismissed = slot is not None and store.dismiss_review_step(args.task, args.reason)
            print(json.dumps({"dismissed": dismissed}))
            if not dismissed:
                print("Refused: the step is closed or unknown, or its publication or release still runs", file=sys.stderr)
            return 0 if dismissed else 1
        step = store.open_review_step()
        print(json.dumps(asdict(step) if step else None))
        return 0
    finally:
        store.close()


if __name__ == "__main__":
    sys.exit(main())
