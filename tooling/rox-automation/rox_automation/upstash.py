"""Optional, expiring snapshot of one automation instance's local queue."""

from __future__ import annotations

import json
import logging
import re
import secrets
import time
from collections.abc import MutableMapping
from dataclasses import dataclass, field
from http.client import HTTPSConnection
from threading import Event

from .state import AutomationStore

LOG = logging.getLogger(__name__)
INTERVAL_SECONDS = 60


@dataclass(frozen=True)
class UpstashStatus:
    host: str
    key: str
    token: str = field(repr=False)

    @classmethod
    def from_env(cls, env: MutableMapping[str, str]) -> UpstashStatus | None:
        # Never pass the daemon's credential down to workers, even when disabled.
        token = env.pop("ROX_AUTO_UPSTASH_REST_TOKEN", "")
        instance = env.get("ROX_AUTO_UPSTASH_INSTANCE", "")
        if not instance:
            return None
        if not re.fullmatch(r"[a-z0-9][a-z0-9_-]{0,47}", instance):
            raise ValueError("Invalid ROX_AUTO_UPSTASH_INSTANCE")
        url = env.get("ROX_AUTO_UPSTASH_REST_URL", "")
        match = re.fullmatch(r"https://([a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.upstash\.io)/?", url)
        if not match:
            raise ValueError("Expected an HTTPS Upstash Redis REST URL")
        if not token or not token.isascii() or not token.isprintable() or " " in token:
            raise ValueError("Invalid ROX_AUTO_UPSTASH_REST_TOKEN")
        return cls(match[1], f"rox:automation:v1:{instance}", token)

    def _write(self, value: str, trace_id: str, parent_id: str) -> bool:
        span_id = secrets.token_hex(8)
        command = ["SET", self.key, value, "EX", 3 * INTERVAL_SECONDS]
        headers = {
            "Authorization": f"Bearer {self.token}",
            "Content-Type": "application/json",
            "traceparent": f"00-{trace_id}-{span_id}-01",
        }
        started = time.monotonic()
        code = 0
        result = "transport_error"
        conn: HTTPSConnection | None = None
        try:
            conn = HTTPSConnection(self.host, timeout=3)
            conn.request("POST", "/", json.dumps(command), headers)
            response = conn.getresponse()
            code = response.status
            if code != 200:
                result = "http_error"
                return False
            result = "invalid_reply"
            reply = json.loads(response.read(4096))
            if not isinstance(reply, dict) or reply.get("result") != "OK" or "error" in reply:
                result = "redis_error"
                return False
            result = "ok"
            return True
        finally:
            if conn is not None:
                conn.close()
            LOG.log(
                logging.DEBUG if result == "ok" else logging.WARNING,
                "automation.snapshot.set key=%s trace_id=%s span_id=%s parent_id=%s duration_ms=%d http=%d result=%s",
                self.key, trace_id, span_id, parent_id, (time.monotonic() - started) * 1000, code, result,
            )

    def publish(self, store: AutomationStore, paused: bool) -> bool:
        started = time.monotonic()
        trace_id, span_id = secrets.token_hex(16), secrets.token_hex(8)
        write_attempted = False
        try:
            stats = store.stats()
            # Only these aggregate values may leave the host, even if healthz grows.
            snapshot = {
                "observed_at": int(time.time()),
                "paused": paused,
                "queued": stats.get("status_queued", 0),
                "active_workers": stats["active_workers"],
                "expired_leases": max(0, stats.get("status_running", 0) - stats["active_workers"]),
                "needs_human": stats.get("status_needs_human", 0),
                "in_review": stats.get("status_in_review", 0),
                "linear_sync_required": stats.get("status_linear_sync_required", 0),
            }
            payload = json.dumps(snapshot)
            write_attempted = True
            ok = self._write(payload, trace_id, span_id)
            outcome = "ok" if ok else "rejected"
        except Exception as exc:
            # Remote responses and exception messages can contain credentials.
            outcome = type(exc).__name__
            ok = False
        LOG.log(
            logging.DEBUG if (ok or write_attempted) else logging.WARNING,
            "automation.snapshot key=%s trace_id=%s span_id=%s duration_ms=%d result=%s",
            self.key, trace_id, span_id, (time.monotonic() - started) * 1000, outcome,
        )
        return ok

    def run(self, store: AutomationStore, paused: bool, stop: Event) -> None:
        while not stop.is_set():
            self.publish(store, paused)
            stop.wait(INTERVAL_SECONDS)
