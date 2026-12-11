"""Slack Web API client + zero-dependency RFC 6455 TLS Socket Mode listener."""

from __future__ import annotations

import base64
import hashlib
import json
import logging
import os
import socket
import ssl
import struct
import threading
import time
import urllib.parse
import urllib.request
from typing import Any, Callable, Optional

LOG = logging.getLogger("rox_automation.slack")


class SlackClient:
    """Minimal Slack Web API client (zero external dependencies)."""

    API_BASE = "https://slack.com/api"

    def __init__(self, bot_token: str, app_token: str = "") -> None:
        self.bot_token = bot_token
        self.app_token = app_token

    def _call(self, method: str, payload: dict[str, Any] | None = None, *, use_app_token: bool = False) -> dict[str, Any]:
        token = self.app_token if use_app_token else self.bot_token
        if not token:
            return {"ok": False, "error": "missing_token"}
        data = json.dumps(payload or {}).encode("utf-8")
        req = urllib.request.Request(
            f"{self.API_BASE}/{method}",
            data=data,
            headers={
                "Authorization": f"Bearer {token}",
                "Content-Type": "application/json; charset=utf-8",
                "User-Agent": "rox-automation/1.0",
            },
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=20) as resp:
            return json.loads(resp.read().decode("utf-8"))

    def post_message(self, channel: str, text: str, *, thread_ts: str | None = None) -> dict[str, Any]:
        if not channel or not self.bot_token:
            return {"ok": False, "error": "unconfigured"}
        payload: dict[str, Any] = {"channel": channel, "text": text, "unfurl_links": False}
        if thread_ts:
            payload["thread_ts"] = thread_ts
        return self._call("chat.postMessage", payload)

    def add_reaction(self, channel: str, timestamp: str, name: str) -> dict[str, Any]:
        if not channel or not self.bot_token:
            return {"ok": False, "error": "unconfigured"}
        return self._call("reactions.add", {"channel": channel, "timestamp": timestamp, "name": name})

    def join_channel(self, channel: str) -> dict[str, Any]:
        if not channel or not self.bot_token:
            return {"ok": False, "error": "unconfigured"}
        return self._call("conversations.join", {"channel": channel})

    def get_permalink(self, channel: str, message_ts: str) -> Optional[str]:
        if not channel or not self.bot_token:
            return None
        qs = urllib.parse.urlencode({"channel": channel, "message_ts": message_ts})
        req = urllib.request.Request(
            f"{self.API_BASE}/chat.getPermalink?{qs}",
            headers={"Authorization": f"Bearer {self.bot_token}", "User-Agent": "rox-automation/1.0"},
            method="GET",
        )
        try:
            with urllib.request.urlopen(req, timeout=15) as resp:
                data = json.loads(resp.read().decode("utf-8"))
                return data.get("permalink") if data.get("ok") else None
        except Exception:
            return None

    def open_socket_mode_url(self) -> str:
        res = self._call("apps.connections.open", {}, use_app_token=True)
        if not res.get("ok") or not res.get("url"):
            raise RuntimeError(f"Slack apps.connections.open failed: {res.get('error')}")
        return str(res["url"])

    def get_channel_history(
        self,
        channel: str,
        *,
        oldest: str | None = None,
        limit: int = 100,
        max_pages: int = 10,
    ) -> list[dict[str, Any]]:
        if not channel or not self.bot_token:
            return []
        collected: list[dict[str, Any]] = []
        cursor: str | None = None
        for _ in range(max(1, max_pages)):
            params: dict[str, Any] = {"channel": channel, "limit": limit, "inclusive": "false"}
            if oldest:
                params["oldest"] = oldest
            if cursor:
                params["cursor"] = cursor
            qs = urllib.parse.urlencode(params)
            req = urllib.request.Request(
                f"{self.API_BASE}/conversations.history?{qs}",
                headers={"Authorization": f"Bearer {self.bot_token}", "User-Agent": "rox-automation/1.0"},
                method="GET",
            )
            with urllib.request.urlopen(req, timeout=15) as resp:
                data = json.loads(resp.read().decode("utf-8"))
            if not data.get("ok"):
                raise RuntimeError(f"Slack conversations.history({channel}) failed: {data.get('error')}")
            collected.extend(data.get("messages") or [])
            next_cursor = ((data.get("response_metadata") or {}).get("next_cursor") or "").strip()
            if not oldest or not next_cursor:
                break
            cursor = next_cursor
        return collected


class _MinimalTLSWebSocket:
    """RFC 6455 client-masked WebSocket over TLS using Python stdlib only."""

    WS_GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"

    def __init__(self, wss_url: str, timeout: float = 30.0) -> None:
        parsed = urllib.parse.urlsplit(wss_url)
        if parsed.scheme != "wss":
            raise ValueError(f"Expected wss:// URL, got {parsed.scheme}")
        host = parsed.hostname
        if not host:
            raise ValueError("Missing hostname in wss URL")
        port = parsed.port or 443
        path = parsed.path or "/"
        if parsed.query:
            path = f"{path}?{parsed.query}"

        raw_sock = socket.create_connection((host, port), timeout=timeout)
        ctx = ssl.create_default_context()
        self.sock = ctx.wrap_socket(raw_sock, server_hostname=host)
        self.sock.settimeout(timeout)

        key = base64.b64encode(os.urandom(16)).decode("ascii")
        handshake = (
            f"GET {path} HTTP/1.1\r\n"
            f"Host: {host}\r\n"
            f"Upgrade: websocket\r\n"
            f"Connection: Upgrade\r\n"
            f"Sec-WebSocket-Key: {key}\r\n"
            f"Sec-WebSocket-Version: 13\r\n"
            f"\r\n"
        ).encode("ascii")
        self.sock.sendall(handshake)

        buf = b""
        while b"\r\n\r\n" not in buf:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise ConnectionError("WebSocket handshake closed prematurely")
            buf += chunk
        header_part, self._extra = buf.split(b"\r\n\r\n", 1)
        status_line = header_part.split(b"\r\n", 1)[0].decode("ascii", errors="replace")
        if " 101 " not in status_line:
            raise ConnectionError(f"WebSocket upgrade rejected: {status_line}")
        expected_accept = base64.b64encode(
            hashlib.sha1((key + self.WS_GUID).encode("ascii")).digest()
        ).decode("ascii")
        if expected_accept.encode("ascii") not in header_part:
            raise ConnectionError("Invalid Sec-WebSocket-Accept header")

    def _recv_exact(self, n: int) -> bytes:
        out = bytearray()
        if self._extra:
            take = min(n, len(self._extra))
            out.extend(self._extra[:take])
            self._extra = self._extra[take:]
        while len(out) < n:
            chunk = self.sock.recv(n - len(out))
            if not chunk:
                raise EOFError("WebSocket closed")
            out.extend(chunk)
        return bytes(out)

    def send_frame(self, opcode: int, payload: bytes) -> None:
        mask = os.urandom(4)
        header = bytearray([0x80 | (opcode & 0x0F)])
        length = len(payload)
        if length < 126:
            header.append(0x80 | length)
        elif length < 65536:
            header.append(0x80 | 126)
            header.extend(struct.pack("!H", length))
        else:
            header.append(0x80 | 127)
            header.extend(struct.pack("!Q", length))
        header.extend(mask)
        masked = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        self.sock.sendall(bytes(header) + masked)

    def send_text(self, text: str) -> None:
        self.send_frame(0x1, text.encode("utf-8"))

    def recv_text(self) -> Optional[str]:
        fragments = bytearray()
        while True:
            b1, b2 = self._recv_exact(2)
            fin = (b1 & 0x80) != 0
            opcode = b1 & 0x0F
            masked = (b2 & 0x80) != 0
            length = b2 & 0x7F
            if length == 126:
                length = struct.unpack("!H", self._recv_exact(2))[0]
            elif length == 127:
                length = struct.unpack("!Q", self._recv_exact(8))[0]
            mask = self._recv_exact(4) if masked else b""
            data = self._recv_exact(length)
            if masked:
                data = bytes(b ^ mask[i % 4] for i, b in enumerate(data))

            if opcode == 0x8:  # Close
                try:
                    self.send_frame(0x8, b"")
                except Exception:
                    pass
                return None
            if opcode == 0x9:  # Ping
                self.send_frame(0xA, data)
                continue
            if opcode == 0xA:  # Pong
                continue
            if opcode in (0x1, 0x0):
                fragments.extend(data)
                if fin:
                    return fragments.decode("utf-8", errors="replace")

    def close(self) -> None:
        try:
            self.sock.close()
        except Exception:
            pass


class SlackSocketListener:
    """Background Socket Mode thread that ACKs envelopes and forwards Events API payloads."""

    def __init__(
        self,
        slack: SlackClient,
        on_event: Callable[[dict[str, Any]], None],
        stop_event: threading.Event,
    ) -> None:
        self.slack = slack
        self.on_event = on_event
        self.stop_event = stop_event
        self.connected = False
        self.last_connected_at: Optional[float] = None
        self.last_error: Optional[str] = None
        self._thread: Optional[threading.Thread] = None

    def start(self) -> None:
        self._thread = threading.Thread(target=self._run_loop, name="slack-socket-mode", daemon=True)
        self._thread.start()

    def _run_loop(self) -> None:
        backoff = 2.0
        while not self.stop_event.is_set():
            ws: Optional[_MinimalTLSWebSocket] = None
            try:
                wss_url = self.slack.open_socket_mode_url()
                ws = _MinimalTLSWebSocket(wss_url, timeout=45.0)
                self.connected = True
                self.last_connected_at = time.time()
                self.last_error = None
                backoff = 2.0
                LOG.info("Slack Socket Mode connected")

                while not self.stop_event.is_set():
                    try:
                        raw = ws.recv_text()
                    except socket.timeout:
                        ws.send_frame(0x9, b"hb")
                        continue
                    if raw is None:
                        LOG.info("Slack Socket Mode closed by peer; reconnecting")
                        break
                    msg = json.loads(raw)
                    env_id = msg.get("envelope_id")
                    if env_id:
                        ws.send_text(json.dumps({"envelope_id": env_id}))
                    msg_type = msg.get("type")
                    if msg_type == "disconnect":
                        LOG.info("Slack requested disconnect (%s); reconnecting", msg.get("reason"))
                        break
                    if msg_type == "events_api":
                        payload = msg.get("payload") or {}
                        event = payload.get("event") or {}
                        threading.Thread(
                            target=self._safe_dispatch,
                            args=(event,),
                            daemon=True,
                        ).start()
            except Exception as exc:
                self.last_error = str(exc)
                LOG.warning("Slack Socket Mode error: %s (retry in %.1fs)", exc, backoff)
            finally:
                self.connected = False
                if ws is not None:
                    ws.close()
            if not self.stop_event.is_set():
                self.stop_event.wait(backoff)
                backoff = min(backoff * 2.0, 60.0)

    def _safe_dispatch(self, event: dict[str, Any]) -> None:
        try:
            self.on_event(event)
        except Exception:
            LOG.exception("Unhandled error processing Slack event")
