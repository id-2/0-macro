#!/usr/bin/env python3
"""Zero-dependency Slack Web API reporter for ROX 24-hour sync daily threads and Russian changelogs."""

from __future__ import annotations

import json
import os
from pathlib import Path
import urllib.error
import urllib.parse
import urllib.request
from typing import Any

DEFAULT_SLACK_TOKEN_FILE = Path("/etc/rox-autosync/slack_bot_token")
MAX_SLACK_TEXT = 3700


def resolve_slack_token() -> tuple[str | None, str]:
    for key in ("ROX_SYNC_SLACK_BOT_TOKEN", "SLACK_ROX_BOT_TOKEN", "SLACK_BOT_TOKEN"):
        val = os.environ.get(key, "").strip()
        if val:
            return val, f"env:{key}"
    cred_dir = os.environ.get("CREDENTIALS_DIRECTORY", "").strip()
    if cred_dir:
        p = Path(cred_dir) / "slack_bot_token"
        if p.is_file():
            val = p.read_text(encoding="utf-8").strip()
            if val:
                return val, f"systemd-credential:{p}"
    if DEFAULT_SLACK_TOKEN_FILE.is_file():
        try:
            val = DEFAULT_SLACK_TOKEN_FILE.read_text(encoding="utf-8").strip()
            if val:
                return val, f"file:{DEFAULT_SLACK_TOKEN_FILE}"
        except PermissionError:
            return None, f"permission-denied:{DEFAULT_SLACK_TOKEN_FILE}"
    return None, "missing"


def chunk_slack_text(text: str, limit: int = MAX_SLACK_TEXT) -> list[str]:
    if len(text) <= limit:
        return [text]
    chunks: list[str] = []
    current: list[str] = []
    current_len = 0
    for line in text.splitlines(keepends=True):
        if current and current_len + len(line) > limit:
            chunks.append("".join(current).rstrip())
            current = [line]
            current_len = len(line)
        else:
            current.append(line)
            current_len += len(line)
    if current:
        chunks.append("".join(current).rstrip())
    return chunks or [text[:limit]]


class SlackSyncReporter:
    """Posts a new daily sync thread every 24 hours, logs step-by-step progress in-thread,
    and publishes the Russian two-group changelog."""

    API_BASE = "https://slack.com/api"

    def __init__(
        self,
        bot_token: str | None,
        *,
        sync_channel: str = "C0CPQVD96RY",
        changelog_channel: str = "C0CRKU7SHAN",
        failures_channel: str = "C0CPR00HQ7L",
        enabled: bool = True,
    ) -> None:
        self.bot_token = (bot_token or "").strip()
        self.sync_channel = sync_channel
        self.changelog_channel = changelog_channel
        self.failures_channel = failures_channel
        self.enabled = bool(enabled and self.bot_token)
        self._joined: set[str] = set()

    def _api(self, method: str, payload: dict[str, Any]) -> dict[str, Any]:
        if not self.enabled:
            return {"ok": False, "error": "disabled_or_missing_token"}
        req = urllib.request.Request(
            f"{self.API_BASE}/{method}",
            data=json.dumps(payload).encode("utf-8"),
            headers={
                "Authorization": f"Bearer {self.bot_token}",
                "Content-Type": "application/json; charset=utf-8",
                "User-Agent": "rox-sync-ctl/3.0",
            },
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=20) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except Exception as exc:
            return {"ok": False, "error": str(exc)}

    def ensure_joined(self, channel: str) -> None:
        if not self.enabled or not channel or channel in self._joined:
            return
        self._api("conversations.join", {"channel": channel})
        self._joined.add(channel)

    def get_permalink(self, channel: str, ts: str) -> str | None:
        if not self.enabled or not channel or not ts:
            return None
        qs = urllib.parse.urlencode({"channel": channel, "message_ts": ts})
        req = urllib.request.Request(
            f"{self.API_BASE}/chat.getPermalink?{qs}",
            headers={
                "Authorization": f"Bearer {self.bot_token}",
                "User-Agent": "rox-sync-ctl/3.0",
            },
            method="GET",
        )
        try:
            with urllib.request.urlopen(req, timeout=15) as resp:
                data = json.loads(resp.read().decode("utf-8"))
                return str(data["permalink"]) if data.get("ok") and data.get("permalink") else None
        except Exception:
            return None

    def post(self, channel: str, text: str, *, thread_ts: str | None = None, broadcast: bool = False) -> dict[str, Any]:
        if not self.enabled or not channel:
            return {"ok": False, "error": "disabled"}
        self.ensure_joined(channel)
        parts = chunk_slack_text(text)
        first_res: dict[str, Any] = {"ok": False}
        active_thread = thread_ts
        for idx, part in enumerate(parts):
            payload: dict[str, Any] = {
                "channel": channel,
                "text": part,
                "unfurl_links": False,
                "unfurl_media": False,
            }
            if active_thread:
                payload["thread_ts"] = active_thread
                if broadcast and idx == 0:
                    payload["reply_broadcast"] = True
            res = self._api("chat.postMessage", payload)
            if idx == 0:
                first_res = res
                if not active_thread and res.get("ok") and res.get("ts"):
                    active_thread = str(res["ts"])
        return first_res

    def start_daily_thread(
        self,
        *,
        date_tag: str,
        target_sha: str,
        upstream_sha: str,
        our_commits_count: int,
        upstream_commits_count: int,
    ) -> tuple[str | None, str | None]:
        msg = (
            f"🔄 *Ежедневная синхронизация и обновление Rox · {date_tag}*\n"
            f"• Репозиторий: <https://github.com/id-2/0-macro|id-2/0-macro> (`main` @ `{target_sha[:10]}`)\n"
            f"• Upstream: <https://github.com/macro-inc/macro|macro-inc/macro> (`main` @ `{upstream_sha[:10]}`)\n"
            f"• Обнаруженная дельта за цикл: *наших коммитов в `main` — {our_commits_count}*, "
            f"*новых коммитов из upstream — {upstream_commits_count}*\n"
            f"_Все этапы ребренда, агентской проверки, автотестов и выпуска публикуются в этом треде._"
        )
        res = self.post(self.sync_channel, msg)
        ts = str(res["ts"]) if res.get("ok") and res.get("ts") else None
        permalink = self.get_permalink(self.sync_channel, ts) if ts else None
        return ts, permalink

    def post_thread_step(self, thread_ts: str | None, text: str) -> dict[str, Any]:
        if not thread_ts:
            return {"ok": False, "error": "no_thread_ts"}
        return self.post(self.sync_channel, text, thread_ts=thread_ts)

    def publish_changelog(self, thread_ts: str | None, slack_mrkdwn: str) -> str | None:
        res = self.post(self.changelog_channel, slack_mrkdwn)
        cl_ts = str(res["ts"]) if res.get("ok") and res.get("ts") else None
        cl_link = self.get_permalink(self.changelog_channel, cl_ts) if cl_ts else None
        if thread_ts:
            if cl_link:
                self.post_thread_step(
                    thread_ts,
                    f"📣 *Ежедневный Changelog опубликован в канале* <#{self.changelog_channel}>: <{cl_link}|открыть запись>\n\n{slack_mrkdwn}",
                )
            else:
                self.post_thread_step(thread_ts, slack_mrkdwn)
        return cl_link

    def alert_failure(self, summary: str, thread_permalink: str | None = None) -> None:
        link_line = f"\n• Тред синхронизации: <{thread_permalink}|открыть в Slack>" if thread_permalink else ""
        self.post(
            self.failures_channel,
            f"⚠️ *Требуется внимание в 24ч-синхронизации Rox*\n{summary}{link_line}",
        )
