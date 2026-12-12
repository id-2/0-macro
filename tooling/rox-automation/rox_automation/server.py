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
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any, Callable, Optional

from .config import Config
from .deepwiki import DeepWikiClient, synthesize_task_spec
from .github_client import GitHubClient, GitHubIssue
from .linear_client import LinearClient, LinearIssue
from .security import (
    detect_prompt_injection,
    is_authorized_github_actor,
    is_authorized_slack_user,
    scan_and_redact_public_text,
    verify_github_signature,
    verify_linear_signature,
)
from .slack_client import SlackClient, SlackSocketListener
from .state import AutomationStore, TaskRecord
from .upstash import UpstashStatus
from .worker import WorktreeWorker

LOG = logging.getLogger("rox_automation.server")
LINEAR_ID_RE = re.compile(r"\b([A-Z]{2,10}-\d+)\b")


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
        self.store = store or AutomationStore(config.db_path)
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
        self._spawn_worker_fn = spawn_worker_fn
        self.stop_event = threading.Event()
        self.socket_listener: Optional[SlackSocketListener] = None
        self._slack_poll_last_ok_at: Optional[float] = None
        self._slack_poll_last_error: Optional[str] = None

    def _dispatch_worker(self, task: TaskRecord, title: str, spec_md: str, linear_issue: Optional[LinearIssue]) -> bool:
        if self.config.pause_autonomous_dispatch:
            LOG.info("Autonomous dispatch paused; task %s stays queued", task.canonical_key)
            return False
        worker_id = f"slot-{int(time.time())}"
        if not self.store.try_claim_execution(
            task.canonical_key, worker_id, self.config.max_concurrent_issues
        ):
            LOG.info("Task %s already claimed or concurrency cap reached", task.canonical_key)
            return False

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
        blocked_trust: bool = False,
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
        if not self.store.try_claim_github_mirror(**fields):
            # A callback may have won before Slack received the Linear ID. Keep the thread.
            return self.store.upsert_task(**fields), None

        labels = ["needs-human" if blocked_trust else "ready-for-agent", "linear-synced"]
        if slack_channel:
            labels.append("origin:slack-intake")
        body = scan_and_redact_public_text(
            f"Linear: {issue.identifier} ({issue.url})\n\n{issue.description}",
            self.config.extra_privacy_patterns,
        ).redacted_text
        try:
            mirror = self.github.create_issue(title=f"[{issue.identifier}] {issue.title}", body=body, labels=labels)
        except Exception:
            # GitHub may already have accepted the POST. Never automatically retry it.
            self.store.upsert_task(**fields, status="needs_human")
            raise

        task = self.store.upsert_task(
            **fields, github_issue_number=mirror.number, status="needs_human" if blocked_trust else "queued"
        )
        try:
            self.linear.attach_url(issue.id, f"GitHub Issue #{mirror.number}", mirror.html_url)
        except Exception:
            LOG.warning("Failed attaching GitHub issue URL to %s", issue.identifier)
        return task, mirror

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

        dedup_key = f"slack:{channel}:{ts}"
        if not self.store.record_event_once(dedup_key, "slack"):
            return {"status": "duplicate"}

        try:
            rx = self.slack.add_reaction(channel, ts, "eyes")
            if not rx.get("ok") and rx.get("error") not in ("already_reacted", "unconfigured"):
                LOG.warning("Slack add_reaction failed on %s/%s: %s", channel, ts, rx.get("error"))
        except Exception as exc:
            LOG.warning("Slack add_reaction raised on %s/%s: %s", channel, ts, exc)

        clean_text = html.unescape(text)
        authorized = is_authorized_slack_user(user_id, self.config.slack_allowed_users)
        injection_hits = detect_prompt_injection(clean_text)
        permalink = self.slack.get_permalink(channel, ts)

        linear_issue: Optional[LinearIssue] = None
        try:
            spec = synthesize_task_spec(
                raw_text=clean_text,
                repo_dir=self.config.repo_dir,
                github_repo=self.config.github_repo,
                slack_permalink=permalink,
                deepwiki=self.deepwiki,
                extra_privacy_literals=self.config.extra_privacy_patterns,
            )

            team_uuid = self.linear.resolve_team_uuid(self.config.linear_team_key)
            blocked_trust = (not authorized) or bool(injection_hits)
            initial_state = self.linear.resolve_state_id(
                team_uuid,
                preferred_type="backlog" if blocked_trust else "unstarted",
                preferred_name="Backlog" if blocked_trust else "Todo",
            )

            desired_labels = list(spec.detected_areas)
            if blocked_trust:
                desired_labels.append(self.config.linear_needs_human_label)
            else:
                desired_labels.append(self.config.linear_ready_label)

            label_ids = self.linear.resolve_valid_label_ids(
                team_uuid,
                desired_labels,
                group_children={self.config.linear_source_group_name: "source:slack"},
            )

            linear_issue = self.linear.create_issue(
                team_uuid=team_uuid,
                title=spec.title,
                description=spec.markdown_body,
                project_id=self.config.linear_project_id,
                state_id=initial_state,
                label_ids=label_ids,
            )
        except Exception:
            if linear_issue is None:
                self.store.delete_event(dedup_key)
            raise

        task, gh_issue = self._mirror_to_github(
            linear_issue, slack_channel=channel, slack_ts=ts, blocked_trust=blocked_trust
        )
        if gh_issue is None:
            return {"status": "duplicate" if task.github_issue_number else task.status,
                    "linear": linear_issue.identifier, "github": task.github_issue_number}

        if blocked_trust:
            reason = "non-allowlisted Slack author" if not authorized else "prompt-injection heuristic triggered"
            self.slack.post_message(
                channel,
                f":shield: Created *{linear_issue.identifier}* ({linear_issue.url}) & GitHub #{gh_issue.number} ({gh_issue.html_url}) in `Backlog` with `needs-human` ({reason}).",
                thread_ts=ts,
            )
            return {
                "status": "needs_human",
                "linear": linear_issue.identifier,
                "github": gh_issue.number,
                "reason": reason,
            }

        self.slack.post_message(
            channel,
            f":white_check_mark: Task registered: *{linear_issue.identifier}* ({linear_issue.url}) + GitHub #{gh_issue.number} ({gh_issue.html_url}).\nDeepWiki context: {'yes' if spec.deepwiki_used else 'repo-fallback'} | Candidate files: {len(spec.candidate_files)} | Dispatching isolated worktree worker...",
            thread_ts=ts,
        )
        dispatched = self._dispatch_worker(task, spec.title, spec.markdown_body, linear_issue)
        return {
            "status": "dispatched" if dispatched else "queued",
            "linear": linear_issue.identifier,
            "github": gh_issue.number,
        }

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

        if self.config.linear_project_id and data.get("projectId") and data.get("projectId") != self.config.linear_project_id:
            return 200, {"status": "ignored", "reason": "different_project"}

        issue = self.linear.get_issue(issue_id)
        if issue is None:
            return 200, {"status": "ignored", "reason": "issue_not_found"}

        if issue.state_type not in ("triage", "backlog", "unstarted"):
            return 200, {"status": "ignored", "reason": f"state_type:{issue.state_type}"}

        has_ready = any(n.lower() == self.config.linear_ready_label.lower() for n in issue.label_names)
        has_nh = any(n.lower() == self.config.linear_needs_human_label.lower() for n in issue.label_names)
        if has_nh:
            return 200, {"status": "ignored", "reason": "needs_human_set"}
        if not has_ready and not (action == "create" and self.config.auto_execute_owner_issues):
            return 200, {"status": "ignored", "reason": "missing_ready_label"}

        task = self.store.find_task(linear_issue_id=issue.id)
        if task is not None and task.status == "creating":
            return 200, {"status": "deduplicated_in_flight", "linear": issue.identifier}
        # Both create and update can precede the originating intake's Linear response.
        if _has_intake_origin(issue) and (action == "create" or not task or task.github_issue_number is None):
            return 200, {"status": "deduplicated_origin_intake", "linear": issue.identifier}
        if task is None or task.github_issue_number is None:
            task, mirror = self._mirror_to_github(issue)
            if mirror is None:
                status = "deduplicated_in_flight" if task.status == "creating" else task.status
                return 200, {"status": status, "linear": issue.identifier, "github": task.github_issue_number}
        dispatched = self._dispatch_worker(task, issue.title, issue.description, issue)
        return 200, {"status": "dispatched" if dispatched else "queued", "linear": issue.identifier,
                     "github": task.github_issue_number}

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

        if event_name != "issues" or action not in ("opened", "labeled") or gh_num is None:
            return 200, {"status": "ignored", "reason": f"{event_name}:{action}"}

        gh_num = int(gh_num)
        title = str(issue_raw.get("title") or "")
        body = str(issue_raw.get("body") or "")
        labels = [str(l.get("name") or "") for l in (issue_raw.get("labels") or []) if isinstance(l, dict)]
        author_login = str((issue_raw.get("user") or {}).get("login") or "")
        author_assoc = str(issue_raw.get("author_association") or "NONE")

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

        # Trust boundary: external non-allowlisted GitHub authors NEVER auto-execute
        if not is_authorized_github_actor(author_login, author_assoc, self.config.github_allowed_authors) or detect_prompt_injection(f"{title}\n{body}"):
            self.github.add_labels(gh_num, ["needs-human"])
            self.github.comment_issue(gh_num, "Held for maintainer review (`needs-human`): external or untrusted issue author.")
            return 200, {"status": "needs_human", "github": gh_num}

        has_ready = "ready-for-agent" in labels
        if not has_ready and not (action == "opened" and self.config.auto_execute_owner_issues):
            return 200, {"status": "ignored", "reason": "missing_ready_label"}

        # Atomic per-issue lock prevents concurrent `opened` + `labeled` webhooks from creating duplicate Linear mirrors
        gh_intake_key = f"github-intake:{gh_num}"
        if not self.store.record_event_once(gh_intake_key, "github_intake"):
            return 200, {"status": "ignored", "reason": "github_intake_in_flight", "github": gh_num}

        # Enrich & mirror into Linear P-ASI-2 so Linear stays single source of truth
        linear_issue: Optional[LinearIssue] = None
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
            linear_issue = self.linear.create_issue(
                team_uuid=team_uuid,
                title=spec.title,
                description=f"GitHub Issue: {gh_url}\n\n{spec.markdown_body}",
                project_id=self.config.linear_project_id,
                state_id=state_id,
                label_ids=label_ids,
            )
        except Exception:
            if linear_issue is None:
                self.store.delete_event(gh_intake_key)
            raise

        task = self.store.upsert_task(
            canonical_key=f"linear:{linear_issue.id}",
            source="github",
            linear_issue_id=linear_issue.id,
            linear_identifier=linear_issue.identifier,
            github_issue_number=gh_num,
            branch_name=linear_issue.branch_name,
            status="queued",
        )
        try:
            self.linear.attach_url(linear_issue.id, f"GitHub Issue #{gh_num}", gh_url)
        except Exception:
            pass
        try:
            self.github.add_labels(gh_num, ["linear-synced"])
            self.github.comment_issue(
                gh_num,
                f"Mirrored to Linear: [{linear_issue.identifier}]({linear_issue.url}) — dispatching isolated worktree worker.",
            )
        except Exception:
            LOG.warning("Failed back-linking Linear %s on GitHub #%d", linear_issue.identifier, gh_num)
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
            if any(n.lower() == self.config.linear_needs_human_label.lower() for n in issue.label_names):
                continue
            existing = self.store.find_task(linear_issue_id=issue.id)
            if _has_intake_origin(issue) and (not existing or existing.github_issue_number is None):
                continue
            if existing is not None and existing.status in ("creating", "running", "in_review", "needs_human", "completed"):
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
                n = self.reconcile_once()
                if n:
                    LOG.info("Reconciler dispatched %d ready issue(s)", n)
            except Exception:
                LOG.exception("Linear reconciler pass failed")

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
            except Exception as exc:
                errors.append(f"{ch}: {exc}")
                LOG.warning("Slack poller failed on channel=%s: %s", ch, exc)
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
        except Exception as exc:
            self._slack_poll_last_error = str(exc)
            LOG.warning("Initial Slack poller pass failed: %s", exc)
        while not self.stop_event.wait(self.config.slack_poll_interval_seconds):
            try:
                self.poll_slack_channels_once()
            except Exception as exc:
                self._slack_poll_last_error = str(exc)
                LOG.warning("Slack poller pass failed: %s", exc)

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
            "stats": self.store.stats(),
        }

    def start_background_loops(self) -> None:
        if self.config.slack_socket_enabled and self.config.slack_app_token and self.config.slack_bot_token:
            for ch in self.config.slack_intake_channels:
                try:
                    self.slack.join_channel(ch)
                except Exception:
                    LOG.warning("Could not auto-join Slack channel %s", ch)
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
            if self.path == "/webhooks/linear":
                code, resp = orch.handle_linear_webhook(raw_body, self.headers.get("Linear-Signature"))
                self._send_json(code, resp)
                return
            if self.path == "/webhooks/github":
                code, resp = orch.handle_github_webhook(
                    raw_body,
                    self.headers.get("X-Hub-Signature-256"),
                    self.headers.get("X-GitHub-Event"),
                    self.headers.get("X-GitHub-Delivery"),
                )
                self._send_json(code, resp)
                return
            self._send_json(404, {"error": "not_found"})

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
