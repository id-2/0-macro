"""Main rox-automation daemon: Linear & GitHub webhooks + Slack Socket Mode + 15m Linear reconciler."""

from __future__ import annotations

import html
import json
import logging
import os
import re
import signal
import sys
import threading
import time
import uuid
from dataclasses import replace
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any, Callable, Optional

from .config import Config
from .deepwiki import DeepWikiClient, synthesize_task_spec
from .github_client import GitHubClient, GitHubIssue
from .linear_client import LinearClient, LinearIssue
from .review_queue import ReviewQueue
from .security import (
    detect_prompt_injection,
    is_authorized_github_actor,
    is_authorized_slack_user,
    verify_github_signature,
    verify_linear_signature,
)
from .slack_client import SlackClient, SlackSocketListener
from .state import AutomationStore, TaskRecord
from .upstash import UpstashStatus
from .worker import WorktreeWorker

LOG = logging.getLogger("rox_automation.server")
LINEAR_ID_RE = re.compile(r"\b([A-Z]{2,10}-\d+)\b")
GITHUB_MIRROR_MARKER = re.compile(r"\n\n<!-- rox-mirror:v1:([0-9a-f]{32}) -->\s*\Z")


def _has_intake_origin(issue: LinearIssue) -> bool:
    return any(n.lower() in ("source:slack", "source:github") for n in issue.label_names)


class Orchestrator:
    """Coordinates Slack intake, Linear webhooks, GitHub webhooks, and bounded worktree workers."""

    def __init__(
        self,
        config: Config,
        *,
        store: AutomationStore | None = None,
        linear: LinearClient | None = None,
        github: GitHubClient | None = None,
        slack: SlackClient | None = None,
        deepwiki: DeepWikiClient | None = None,
        worker: WorktreeWorker | None = None,
        spawn_worker_fn: Callable[[TaskRecord, str, str, Optional[LinearIssue]], None] | None = None,
    ) -> None:
        self.config = config
        self.started_at = time.time()
        self.store = store or AutomationStore(config.db_path, review_sequence=config.review_sequence)
        self.linear = linear or LinearClient(config.linear_api_key)
        self.github = github or GitHubClient(config.github_repo, config.github_token)
        self.slack = slack or SlackClient(config.slack_bot_token, config.slack_app_token)
        self.deepwiki = deepwiki or DeepWikiClient(config.deepwiki_mcp_url, config.github_repo)
        self.worker = worker or WorktreeWorker(
            config=config,
            store=self.store,
            linear=self.linear,
            github=self.github,
            slack=self.slack,
        )
        self.review_queue = ReviewQueue(
            config=config, store=self.store, linear=self.linear, github=self.github, on_released=self.reconcile_once,
        )
        self._spawn_worker_fn = spawn_worker_fn
        self.stop_event = threading.Event()
        self.socket_listener: Optional[SlackSocketListener] = None
        self._slack_poll_last_ok_at: Optional[float] = None
        self._slack_poll_last_error: Optional[str] = None

    def _linear_hold_reason(self, issue: LinearIssue) -> str | None:
        if self.config.pause_autonomous_dispatch:
            return "paused"
        if issue.archived_at:
            return "archived"
        if self.config.linear_project_id and issue.project_id != self.config.linear_project_id:
            return "different_project"
        if issue.state_type != "unstarted":
            return f"state_type:{issue.state_type}"
        labels = {name.lower() for name in issue.label_names}
        if self.config.linear_needs_human_label.lower() in labels:
            return "needs_human_set"
        if self.config.linear_ready_label.lower() not in labels:
            return "missing_ready_label"
        if detect_prompt_injection(f"{issue.title}\n{issue.description}"):
            return "untrusted_content"
        return None

    def _dispatch_worker(self, task: TaskRecord, title: str, spec_md: str, linear_issue: Optional[LinearIssue]) -> bool:
        if self.config.pause_autonomous_dispatch:
            LOG.info("Autonomous dispatch paused; task %s stays queued", task.canonical_key)
            return False
        worker_id = uuid.uuid4().hex
        if not self.store.try_claim_execution(
            task.canonical_key, worker_id, self.config.max_concurrent_issues
        ):
            LOG.info("Task %s already claimed or concurrency cap reached", task.canonical_key)
            return False

        task = replace(
            task, worker_id=worker_id, status="running",
            branch_name=linear_issue.branch_name if linear_issue else task.branch_name,
        )
        if self._spawn_worker_fn is not None:
            self._spawn_worker_fn(task, title, spec_md, linear_issue)
            return True

        t = threading.Thread(
            target=self.worker.execute_task,
            args=(task,),
            kwargs={"title": title, "spec_md": spec_md, "linear_issue": linear_issue},
            name=f"worker-{task.canonical_key[:24]}",
            daemon=True,
        )
        t.start()
        return True

    def _mirror_to_github(
        self,
        issue: LinearIssue,
        *,
        slack_channel: str | None = None,
        slack_ts: str | None = None,
    ) -> tuple[TaskRecord, GitHubIssue | None]:
        fields = dict(
            canonical_key=f"linear:{issue.id}",
            source="slack" if slack_channel else "linear",
            linear_issue_id=issue.id,
            linear_identifier=issue.identifier,
            branch_name=issue.branch_name,
            slack_channel=slack_channel,
            slack_ts=slack_ts,
        )
        token = uuid.uuid4().hex
        if not self.store.try_claim_github_mirror(token=token, **fields):
            # A callback may have won before Slack received the Linear ID. Keep the thread.
            return self.store.upsert_task(**fields), None

        labels = ["ready-for-agent", "linear-synced"]
        if slack_channel:
            labels.append("origin:slack-intake")
        title = "Approved automation change"
        body = f"Approved change tracked by the automation service.\n\n<!-- rox-mirror:v1:{token} -->"
        try:
            mirror = self.github.create_issue(title=title, body=body, labels=labels)
        except Exception:
            # Only an authoritative read can resolve this claim; never repeat the POST.
            self.store.mark_github_mirror_uncertain(issue.id)
            raise

        saved = self.store.finish_github_mirror(issue.id, mirror.number)
        task = self.store.upsert_task(**fields)
        if saved and self._attach_github_mirror(task.canonical_key, issue, mirror):
            return task, mirror
        current = self.store.find_task(linear_issue_id=issue.id)
        return current, None

    def _attach_github_mirror(self, key: str, issue: LinearIssue, mirror: GitHubIssue) -> bool:
        try:
            if not self.linear.attach_url(issue.id, f"GitHub Issue #{mirror.number}", mirror.html_url):
                raise RuntimeError("Missing Linear attachment acknowledgement")
        except Exception:
            self.store.finish_intake_link(key, confirmed=False)
            LOG.warning("GitHub mirror attachment result is unconfirmed")
            return False
        self.store.finish_intake_link(key, confirmed=True)
        return True

    def _recover_github_mirror(self, task: TaskRecord) -> bool:
        candidate = self.store.get_github_mirror_candidate(task.canonical_key)
        if not candidate or not task.linear_issue_id:
            return False
        token, number = candidate
        try:
            mirror = self.github.get_issue(number)
        except Exception:
            return False
        match = GITHUB_MIRROR_MARKER.search(mirror.body)
        labels = {label.lower() for label in mirror.labels}
        if mirror.number != number or match is None or match[1] != token or "linear-synced" not in labels:
            return False
        current = self.linear.get_issue(task.linear_issue_id)
        if current is None:
            return False
        held = (
            mirror.state != "open" or "needs-human" in labels or "ready-for-agent" not in labels
            or self._linear_hold_reason(current) is not None
        )
        if not self.store.finish_github_mirror(current.id, number, read_back=True, held=held) or held:
            return False
        if not self._attach_github_mirror(task.canonical_key, current, mirror):
            return False
        return self._dispatch_worker(replace(task, github_issue_number=number), current.title, current.description, current)

    # ---- Stage A + B: Slack Intake ----

    def handle_slack_event(self, event: dict[str, Any]) -> dict[str, Any]:
        ev_type = event.get("type")
        if ev_type not in ("message", "app_mention"):
            return {"status": "ignored", "reason": f"event_type:{ev_type}"}
        if event.get("bot_id") or event.get("subtype"):
            return {"status": "ignored", "reason": "bot_or_subtype"}
        user_id = event.get("user")
        if self.config.slack_bot_user_id and user_id == self.config.slack_bot_user_id:
            return {"status": "ignored", "reason": "self_message"}

        channel = event.get("channel") or ""
        ts = event.get("ts") or ""
        text = (event.get("text") or "").strip()
        if not channel or not ts or not text:
            return {"status": "ignored", "reason": "empty_event"}

        # Ignore thread replies in intake channel (only top-level messages create new tasks)
        if ev_type == "message" and event.get("thread_ts") and event.get("thread_ts") != ts:
            return {"status": "ignored", "reason": "thread_reply"}

        if ev_type == "message" and channel not in self.config.slack_intake_channels:
            return {"status": "ignored", "reason": "channel_not_in_intake"}
        if ev_type == "app_mention" and self.config.slack_mention_channels and channel not in self.config.slack_mention_channels and channel not in self.config.slack_intake_channels:
            return {"status": "ignored", "reason": "mention_channel_not_allowed"}

        fresh = self.store.quarantine_slack_once(
            f"slack_quarantine:{channel}:{ts}",
            json.dumps({"type": ev_type, "channel": channel, "user": user_id, "ts": ts, "text": event["text"]}),
        )
        project = self.config.private_linear_intake_project_id
        if self.config.pause_autonomous_dispatch or not project or project != self.config.linear_project_id:
            return {"status": "quarantined", "reason": "local_only"} if fresh else {"status": "duplicate"}

        authorized = is_authorized_slack_user(user_id, self.config.slack_allowed_users)
        clean_text = html.unescape(text)
        dedup_key = f"slack:{channel}:{ts}"
        if not self.store.record_event_once(dedup_key, "slack"):
            return {"status": "duplicate"}
        try:
            team_uuid = self.linear.resolve_team_uuid(self.config.linear_team_key)
            backlog = self.linear.resolve_state_id(team_uuid, preferred_type="backlog")
            labels = {label.name.lower(): label for label in self.linear.list_labels(team_uuid) if not label.is_group}
            hold = labels.get(self.config.linear_needs_human_label.lower())
            source = labels.get("source:slack")
        except Exception:
            self.store.delete_event(dedup_key)
            raise
        if not backlog or not hold or not source or (hold.parent_id and hold.parent_id == source.parent_id):
            self.store.delete_event(dedup_key)
            return {"status": "quarantined", "reason": "hold_not_configured"}

        # Atomic reservation stays in place if an attempted remote write loses its reply.
        issue = self.linear.create_issue(
            team_uuid=team_uuid, title="Slack request awaiting approval", description=clean_text,
            project_id=project, state_id=backlog, label_ids=[hold.id, source.id],
        )
        guarded = (
            issue.project_id == project and issue.state_type == "backlog" and not issue.archived_at
            and self.config.linear_needs_human_label.lower() in {name.lower() for name in issue.label_names}
        )
        self.store.upsert_task(
            canonical_key=f"linear:{issue.id}", source="slack",
            linear_issue_id=issue.id, linear_identifier=issue.identifier,
            slack_channel=channel, slack_ts=ts, status="quarantined" if guarded else "intake_sync_uncertain",
        )
        return {"status": ("quarantined" if authorized else "needs_human") if guarded else "intake_sync_uncertain",
                "linear": issue.identifier}

    # ---- Stage C1: Linear Webhook (Guide 03) ----

    def handle_linear_webhook(self, raw_body: bytes, signature: str | None) -> tuple[int, dict[str, Any]]:
        if not verify_linear_signature(raw_body, signature, self.config.linear_webhook_secret):
            return 401, {"error": "invalid_linear_signature"}
        try:
            payload = json.loads(raw_body.decode("utf-8"))
        except Exception:
            return 400, {"error": "invalid_json"}

        webhook_id = str(payload.get("webhookId") or "")
        data = payload.get("data") or {}
        action = payload.get("action")
        res_type = payload.get("type")
        issue_id = str(data.get("id") or "")
        updated_at = str(data.get("updatedAt") or payload.get("createdAt") or "")
        dedup_key = f"linear-wh:{webhook_id}:{issue_id}:{action}:{updated_at}"
        if not self.store.record_event_once(dedup_key, "linear_webhook"):
            return 200, {"status": "duplicate"}

        if res_type != "Issue" or action not in ("create", "update"):
            return 200, {"status": "ignored", "reason": f"{res_type}:{action}"}

        if self.config.pause_autonomous_dispatch:
            return 200, {"status": "quarantined", "reason": "paused"}
        if self.config.linear_project_id and data.get("projectId") and data.get("projectId") != self.config.linear_project_id:
            return 200, {"status": "ignored", "reason": "different_project"}

        issue = self.linear.get_issue(issue_id)
        if issue is None:
            return 200, {"status": "ignored", "reason": "issue_not_found"}

        if (reason := self._linear_hold_reason(issue)) is not None:
            return 200, {"status": "quarantined", "reason": reason}

        task = self.store.find_task(linear_issue_id=issue.id)
        if task is not None and task.status == "creating":
            return 200, {"status": "deduplicated_in_flight", "linear": issue.identifier}
        if task is not None and task.status == "mirror_uncertain":
            dispatched = self._recover_github_mirror(task)
            current = self.store.find_task(linear_issue_id=issue.id)
            return 200, {"status": "dispatched" if dispatched else current.status,
                         "linear": issue.identifier, "github": current.github_issue_number}
        # A Slack-origin row starts held; only a current, approved update can release it.
        approved_slack = (
            task is not None and task.source == "slack" and task.status == "quarantined" and action == "update"
            and self.config.private_linear_intake_project_id == issue.project_id
        )
        if _has_intake_origin(issue) and (action == "create" or not task or task.github_issue_number is None) and not approved_slack:
            return 200, {"status": "deduplicated_origin_intake", "linear": issue.identifier}
        if task is None or task.github_issue_number is None:
            task, mirror = self._mirror_to_github(
                issue, slack_channel=task.slack_channel if approved_slack else None,
                slack_ts=task.slack_ts if approved_slack else None,
            )
            if mirror is None:
                status = "deduplicated_in_flight" if task.status == "creating" else task.status
                return 200, {"status": status, "linear": issue.identifier, "github": task.github_issue_number}
        dispatched = self._dispatch_worker(task, issue.title, issue.description, issue)
        current = task if dispatched else self.store.find_task(linear_issue_id=issue.id)
        return 200, {"status": "dispatched" if dispatched else current.status, "linear": issue.identifier,
                     "github": current.github_issue_number}

    # ---- Stage C2: GitHub Webhook ----

    def handle_github_webhook(
        self, raw_body: bytes, signature: str | None, event_name: str | None, delivery_id: str | None
    ) -> tuple[int, dict[str, Any]]:
        if not verify_github_signature(raw_body, signature, self.config.github_webhook_secret):
            return 401, {"error": "invalid_github_signature"}
        if event_name == "ping":
            return 200, {"status": "pong"}
        try:
            payload = json.loads(raw_body.decode("utf-8"))
        except Exception:
            return 400, {"error": "invalid_json"}

        action = payload.get("action")
        issue_raw = payload.get("issue") or {}
        gh_num = issue_raw.get("number")
        dedup_key = f"gh-wh:{delivery_id or f'{event_name}:{action}:{gh_num}'}"
        if not self.store.record_event_once(dedup_key, "github_webhook"):
            return 200, {"status": "duplicate"}

        if self.config.review_sequence and self.review_queue.concerns(event_name, payload):
            # The payload only says that something changed; the verdict is read from GitHub.
            try:
                return 200, {"status": self.review_queue.advance()}
            except Exception:
                self.store.delete_event(dedup_key)
                raise

        if event_name != "issues" or action not in ("opened", "labeled") or gh_num is None:
            return 200, {"status": "ignored", "reason": f"{event_name}:{action}"}

        gh_num = int(gh_num)
        title = str(issue_raw.get("title") or "")
        body = str(issue_raw.get("body") or "")
        labels = {str(l.get("name") or "").lower() for l in (issue_raw.get("labels") or []) if isinstance(l, dict)}
        author_login = str((issue_raw.get("user") or {}).get("login") or "")
        author_assoc = str(issue_raw.get("author_association") or "NONE")
        repository = payload.get("repository") or {}
        repo_name = str(repository.get("full_name") or "")
        if repo_name and repo_name.lower() != self.config.github_repo.lower():
            return 200, {"status": "ignored", "reason": "different_repository"}
        if repository.get("archived"):
            return 200, {"status": "quarantined", "reason": "archived", "github": gh_num}
        if "linear-synced" in labels and (marker := GITHUB_MIRROR_MARKER.search(body)):
            # A signed callback provides a locator only. Never adopt its unconfirmed result.
            self.store.note_github_mirror_candidate(marker[1], gh_num)
            return 200, {"status": "ignored", "reason": "mirror_callback"}

        # Anti-loop check 1: already correlated in SQLite or explicitly mirrored with Linear ID
        existing = self.store.find_task(github_issue_number=gh_num)
        if existing is not None:
            return 200, {"status": "ignored", "reason": "already_tracked", "canonical_key": existing.canonical_key}

        lin_match = LINEAR_ID_RE.search(f"{title}\n{body}")
        if lin_match:
            lin_ident = lin_match.group(1)
            # Title/body are author-controlled, even for a signed webhook. Never bind by text.
            if self.store.find_task(linear_identifier=lin_ident) is not None:
                return 200, {"status": "ignored", "reason": "mirrored_linear_task", "linear": lin_ident}
            if "linear-synced" in labels or "origin:slack-intake" in labels:
                return 200, {"status": "ignored", "reason": "mirror_label_present"}

        if self.config.pause_autonomous_dispatch:
            return 200, {"status": "quarantined", "reason": "paused", "github": gh_num}
        if issue_raw.get("state") != "open":
            return 200, {"status": "quarantined", "reason": "archived_or_not_open", "github": gh_num}
        if "needs-human" in labels or self.config.linear_needs_human_label.lower() in labels:
            return 200, {"status": "quarantined", "reason": "needs_human_set", "github": gh_num}

        # Do not write back to the public issue for an untrusted request.
        if not is_authorized_github_actor(author_login, author_assoc, self.config.github_allowed_authors) or detect_prompt_injection(f"{title}\n{body}"):
            return 200, {"status": "needs_human", "github": gh_num, "reason": "untrusted_source"}

        has_ready = "ready-for-agent" in labels
        if not has_ready:
            return 200, {"status": "ignored", "reason": "missing_ready_label"}

        # Atomic per-issue lock prevents concurrent `opened` + `labeled` webhooks from creating duplicate Linear mirrors
        gh_intake_key = f"github-intake:{gh_num}"
        if not self.store.record_event_once(gh_intake_key, "github_intake"):
            return 200, {"status": "ignored", "reason": "github_intake_in_flight", "github": gh_num}

        # Enrich & mirror into Linear P-ASI-2 so Linear stays single source of truth
        try:
            spec = synthesize_task_spec(
                raw_text=f"{title}\n\n{body}",
                repo_dir=self.config.repo_dir,
                github_repo=self.config.github_repo,
                deepwiki=self.deepwiki,
                extra_privacy_literals=self.config.extra_privacy_patterns,
            )
            team_uuid = self.linear.resolve_team_uuid(self.config.linear_team_key)
            state_id = self.linear.resolve_state_id(team_uuid, preferred_type="unstarted", preferred_name="Todo")
            label_ids = self.linear.resolve_valid_label_ids(
                team_uuid,
                [self.config.linear_ready_label, *spec.detected_areas],
                group_children={self.config.linear_source_group_name: "source:github"},
            )
            gh_url = str(issue_raw.get("html_url") or f"https://github.com/{self.config.github_repo}/issues/{gh_num}")
        except Exception:
            self.store.delete_event(gh_intake_key)
            raise

        # Keep the per-issue reservation after an ambiguous write.
        linear_issue = self.linear.create_issue(
            team_uuid=team_uuid,
            title=spec.title,
            description=f"GitHub Issue: {gh_url}\n\n{spec.markdown_body}",
            project_id=self.config.linear_project_id,
            state_id=state_id,
            label_ids=label_ids,
        )
        reason = self._linear_hold_reason(linear_issue)
        task = self.store.upsert_task(
            canonical_key=f"linear:{linear_issue.id}",
            source="github",
            linear_issue_id=linear_issue.id,
            linear_identifier=linear_issue.identifier,
            github_issue_number=gh_num,
            branch_name=linear_issue.branch_name,
            status="needs_human" if reason else "intake_linking",
        )
        if reason:
            return 200, {"status": "quarantined", "linear": linear_issue.identifier,
                         "github": gh_num, "reason": reason}
        try:
            if not self.linear.attach_url(linear_issue.id, f"GitHub Issue #{gh_num}", gh_url):
                raise RuntimeError("Missing Linear attachment acknowledgement")
            self.github.add_labels(gh_num, ["linear-synced"])
            if not self.github.comment_issue(gh_num, "Approved request registered by the automation service.").get("id"):
                raise RuntimeError("Missing GitHub comment acknowledgement")
        except Exception:
            self.store.finish_intake_link(task.canonical_key, confirmed=False)
            LOG.warning("GitHub intake synchronization is unconfirmed")
            return 200, {"status": "intake_sync_uncertain", "linear": linear_issue.identifier, "github": gh_num}
        self.store.finish_intake_link(task.canonical_key, confirmed=True)
        dispatched = self._dispatch_worker(task, spec.title, spec.markdown_body, linear_issue)
        return 200, {"status": "dispatched" if dispatched else "queued", "linear": linear_issue.identifier, "github": gh_num}

    # ---- 15-min Linear Reconciliation Poller (Symphony / linear-triage safety net) ----

    def reconcile_once(self) -> int:
        if self.config.pause_autonomous_dispatch or not self.config.linear_api_key:
            return 0
        team_uuid = self.linear.resolve_team_uuid(self.config.linear_team_key)
        issues = self.linear.list_ready_issues(
            team_uuid=team_uuid,
            label_name=self.config.linear_ready_label,
            project_id=self.config.linear_project_id,
        )
        dispatched = 0
        for issue in issues:
            if self._linear_hold_reason(issue) is not None:
                continue
            existing = self.store.find_task(linear_issue_id=issue.id)
            if existing is not None and existing.status == "mirror_uncertain":
                dispatched += int(self._recover_github_mirror(existing))
                continue
            if existing is not None and existing.source == "slack" and existing.status == "quarantined":
                if self.config.private_linear_intake_project_id != issue.project_id:
                    continue
                task, mirror = self._mirror_to_github(issue, slack_channel=existing.slack_channel, slack_ts=existing.slack_ts)
                if mirror is not None:
                    dispatched += int(self._dispatch_worker(task, issue.title, issue.description, issue))
                continue
            if _has_intake_origin(issue) and (not existing or existing.github_issue_number is None):
                continue
            if existing is not None and existing.status != "queued":
                continue
            task = self.store.upsert_task(
                canonical_key=f"linear:{issue.id}",
                source="linear_reconciler",
                linear_issue_id=issue.id,
                linear_identifier=issue.identifier,
                branch_name=issue.branch_name,
                status="queued",
            )
            if self._dispatch_worker(task, issue.title, issue.description, issue):
                dispatched += 1
        return dispatched

    def _reconcile_loop(self) -> None:
        while not self.stop_event.wait(self.config.reconcile_interval_seconds):
            try:
                self.review_queue.advance()
            except Exception:
                LOG.warning("Review reconciliation failed")
            try:
                n = self.reconcile_once()
                if n:
                    LOG.info("Reconciler dispatched %d ready issue(s)", n)
            except Exception:
                LOG.warning("Linear reconciliation failed")

    def poll_slack_channels_once(self) -> int:
        """Poll configured Slack intake channels via paginated conversations.history with persistent watermarks.
        Isolates per-channel errors and only advances each channel's watermark through successfully processed timestamps.
        """
        processed = 0
        errors: list[str] = []
        for ch in self.config.slack_intake_channels:
            try:
                wm_key = f"slack_watermark:{ch}"
                watermark = self.store.get_kv(wm_key)
                if watermark is None:
                    init_ts = f"{self.started_at:.6f}"
                    self.store.set_kv(wm_key, init_ts)
                    LOG.info("Initialized Slack poller watermark channel=%s ts=%s", ch, init_ts)
                    continue

                msgs = self.slack.get_channel_history(ch, oldest=watermark, limit=100)
                if not msgs:
                    continue
                try:
                    wm_float = float(watermark)
                except ValueError:
                    wm_float = 0.0
                ordered = sorted(
                    (m for m in msgs if m.get("ts")),
                    key=lambda m: float(m["ts"]),
                )
                advanced_ts = watermark
                try:
                    for msg in ordered:
                        ts = str(msg["ts"])
                        if float(ts) <= wm_float:
                            continue
                        ev = dict(msg)
                        ev["type"] = "message"
                        ev["channel"] = ch
                        res = self.handle_slack_event(ev)
                        LOG.info("Slack poller channel=%s ts=%s result=%s", ch, ts, res.get("status"))
                        advanced_ts = ts
                        if res.get("status") not in ("ignored", "duplicate"):
                            processed += 1
                finally:
                    if advanced_ts != watermark:
                        self.store.set_kv(wm_key, advanced_ts)
            except Exception:
                errors.append("slack_poll_failed")
                LOG.warning("Slack polling failed")
        if errors:
            self._slack_poll_last_error = "; ".join(errors)
        else:
            self._slack_poll_last_ok_at = time.time()
            self._slack_poll_last_error = None
        return processed

    def _slack_poll_loop(self) -> None:
        # Initialize watermarks immediately on startup before sleeping
        try:
            self.poll_slack_channels_once()
        except Exception:
            self._slack_poll_last_error = "slack_poll_failed"
            LOG.warning("Initial Slack poll failed")
        while not self.stop_event.wait(self.config.slack_poll_interval_seconds):
            try:
                self.poll_slack_channels_once()
            except Exception:
                self._slack_poll_last_error = "slack_poll_failed"
                LOG.warning("Slack poll failed")

    def health_payload(self) -> dict[str, Any]:
        return {
            "ok": True,
            "uptime_s": round(time.time() - self.started_at, 1),
            "repo": self.config.github_repo,
            "linear_team": self.config.linear_team_key,
            "pause_autonomous_dispatch": self.config.pause_autonomous_dispatch,
            "slack_socket_connected": bool(self.socket_listener and self.socket_listener.connected),
            "slack_socket_error": self.socket_listener.last_error if self.socket_listener else None,
            "slack_poller_enabled": bool(self.config.slack_poll_enabled and self.config.slack_bot_token),
            "slack_poller_last_ok_at": self._slack_poll_last_ok_at,
            "slack_poller_error": self._slack_poll_last_error,
            "review_step": self.review_queue.health(),
            "stats": self.store.stats(),
        }

    def start_background_loops(self) -> None:
        self.store.mark_interrupted_releases()
        if self.config.slack_socket_enabled and self.config.slack_app_token and self.config.slack_bot_token:
            self.socket_listener = SlackSocketListener(self.slack, self.handle_slack_event, self.stop_event)
            self.socket_listener.start()
        if self.config.slack_poll_enabled and self.config.slack_bot_token:
            threading.Thread(target=self._slack_poll_loop, name="slack-channel-poller", daemon=True).start()
        threading.Thread(target=self._reconcile_loop, name="linear-reconciler", daemon=True).start()


def make_http_handler(orch: Orchestrator) -> type[BaseHTTPRequestHandler]:
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format: str, *args: Any) -> None:
            LOG.info("HTTP %s - %s", self.address_string(), format % args)

        def _send_json(self, status: int, body: dict[str, Any]) -> None:
            raw = json.dumps(body).encode("utf-8")
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

        def do_GET(self) -> None:
            if self.path in ("/healthz", "/health"):
                self._send_json(200, orch.health_payload())
                return
            self._send_json(404, {"error": "not_found"})

        def do_POST(self) -> None:
            length = int(self.headers.get("Content-Length") or "0")
            if length > 2 * 1024 * 1024:
                self._send_json(413, {"error": "payload_too_large"})
                return
            raw_body = self.rfile.read(length)
            try:
                if self.path == "/webhooks/linear":
                    code, resp = orch.handle_linear_webhook(raw_body, self.headers.get("Linear-Signature"))
                elif self.path == "/webhooks/github":
                    code, resp = orch.handle_github_webhook(
                        raw_body,
                        self.headers.get("X-Hub-Signature-256"),
                        self.headers.get("X-GitHub-Event"),
                        self.headers.get("X-GitHub-Delivery"),
                    )
                else:
                    code, resp = 404, {"error": "not_found"}
            except Exception:
                LOG.warning("Webhook processing failed")
                code, resp = 502, {"error": "webhook_processing_unconfirmed"}
            self._send_json(code, resp)

    return Handler


def run_server() -> None:
    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(name)s: %(message)s")
    cfg = Config.from_env()
    status = UpstashStatus.from_env(os.environ)
    orch = Orchestrator(cfg)
    httpd = ThreadingHTTPServer((cfg.host, cfg.port), make_http_handler(orch))
    orch.start_background_loops()
    publisher = None
    if status is not None:
        publisher = threading.Thread(
            target=status.run,
            args=(orch.store, cfg.pause_autonomous_dispatch, orch.stop_event),
            name="automation-status",
            daemon=True,
        )
        publisher.start()

    def _shutdown(signum: int, _frame: Any) -> None:
        LOG.info("Received signal %s; shutting down", signum)
        orch.stop_event.set()
        threading.Thread(target=httpd.shutdown, daemon=True).start()

    signal.signal(signal.SIGTERM, _shutdown)
    signal.signal(signal.SIGINT, _shutdown)
    LOG.info("rox-automation listening on http://%s:%d (public %s)", cfg.host, cfg.port, cfg.public_base_url)
    try:
        httpd.serve_forever()
    finally:
        orch.stop_event.set()
        if publisher is not None:
            # DNS resolution can outlast the HTTP socket timeout.
            publisher.join(timeout=5)
            if publisher.is_alive():
                LOG.warning("Status publisher exceeded the shutdown deadline")
        orch.store.close()


if __name__ == "__main__":
    run_server()
