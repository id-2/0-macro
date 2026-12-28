"""Bounded, evidence-only GETs for an operator-approved release manifest."""

from __future__ import annotations

from concurrent.futures import Future
from contextlib import closing
import hashlib
from http.client import HTTPException, HTTPSConnection
from ipaddress import ip_address
import re
import secrets
import signal
import socket
import ssl
import threading
import time
from urllib.parse import urlsplit

from .frontend_release import ReleaseError, validate_origin
from .release import http_deadline, verification_headers

MAX_BYTES = 4 * 1024 * 1024
DEADLINE = 10
_DNS_SLOT = threading.Lock()


def _validate_url(url: str) -> None:
    # Only canonical names and ordinary static routes. No user info, IP
    # literals, nonstandard ports, encodings, fragments or signed URLs.
    if not isinstance(url, str) or len(url) > 2048 or not re.fullmatch(
        r"https://[a-z0-9.-]+(?:/[a-zA-Z0-9._~@/-]*)?", url
    ):
        raise ValueError("Expected a public HTTPS route")
    parts = urlsplit(url)
    try:
        validate_origin(f"{parts.scheme}://{parts.netloc}")
    except ReleaseError:
        raise ValueError("Invalid scenario origin") from None
    labels = parts.netloc.split(".")
    if (
        len(parts.netloc) > 253 or len(labels) < 2
        or not re.fullmatch("[a-z]{2,63}", labels[-1])
        or labels[-1] in {"local", "localhost", "internal", "lan", "home", "arpa"}
        or not all(re.fullmatch("[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?", s) for s in labels)
        or "//" in parts.path or set(parts.path.split("/")) & {".", ".."}
    ):
        raise ValueError("Invalid public route or path")


def validate_scenarios(scenarios: list) -> None:
    if not isinstance(scenarios, list) or not 1 <= len(scenarios) <= 100:
        raise ValueError("Expected 1 to 100 scenarios")
    seen_ids, seen_urls = set(), set()
    for row in scenarios:
        if not isinstance(row, dict) or row.keys() != {"id", "url", "target", "sha256"}:
            raise ValueError("Unexpected scenario fields")
        if not isinstance(row["id"], str) or not re.fullmatch("[A-Za-z0-9][A-Za-z0-9_.-]{0,63}", row["id"]):
            raise ValueError("Invalid scenario ID")
        if not isinstance(row["sha256"], str) or not re.fullmatch("[0-9a-f]{64}", row["sha256"]):
            raise ValueError("Expected a body SHA-256")
        _validate_url(row["url"])
        _validate_url(row["target"])
        source = row["url"] if urlsplit(row["url"]).path else row["url"] + "/"
        if row["id"] in seen_ids or source in seen_urls:
            raise ValueError("Duplicate scenario ID or input route")
        seen_ids.add(row["id"])
        seen_urls.add(source)


def classify(observation: dict) -> str:
    """Read-only replay. A historical 200 without route and body proof cannot pass."""
    if not isinstance(observation, dict):
        return "BLOCKED"
    first, final = observation.get("first"), observation.get("finalStatus")
    if any(type(code) is not int or not 100 <= code <= 599 for code in (first, final)):
        return "BLOCKED"
    if first >= 400 or final >= 400:
        return "HTTP_FAIL"
    if not all(isinstance(observation.get(k), str) and observation[k] for k in ("url", "expected", "target")):
        return "BLOCKED"
    redirect = observation["url"] != observation["expected"]
    if (
        observation["target"] != observation["expected"] or first != (308 if redirect else 200)
        or 300 <= final < 400 or (redirect and observation.get("direct308") is False)
    ):
        return "ROUTE_FAIL"
    if final != 200:
        return "HTTP_FAIL"
    hops = observation.get("hopCount")
    if type(hops) is not int or observation.get("direct308") is not redirect:
        return "BLOCKED"
    if hops != int(redirect):
        return "ROUTE_FAIL"
    if observation.get("contentMatches") is False:
        return "CONTENT_FAIL"
    # Do not accept a legacy "contentMatches" flag as independent proof.
    expected, actual = observation.get("expectedSha256"), observation.get("bodySha256")
    if not all(isinstance(s, str) and re.fullmatch("[0-9a-f]{64}", s) for s in (expected, actual)):
        return "BLOCKED"
    return "PASS" if expected == actual else "CONTENT_FAIL"


def _resolve(host: str, port: int):
    # Native getaddrinfo may not return to Python on SIGALRM. Only the daemon
    # owns the slot, so abandoning a wait cannot start another stuck lookup.
    if _DNS_SLOT.locked():
        raise TimeoutError("Resolver busy")
    result = Future()

    def lookup():
        try:
            if not _DNS_SLOT.acquire(blocking=False):
                raise TimeoutError("Resolver busy")
            try:
                records = socket.getaddrinfo(host + ".", port, type=socket.SOCK_STREAM)
            finally:
                _DNS_SLOT.release()
        except Exception as exc:
            result.set_exception(exc)
        else:
            result.set_result(records)

    try:
        threading.Thread(target=lookup, daemon=True, name="release-qa-dns").start()
    except RuntimeError as exc:
        raise OSError("Resolver unavailable") from exc
    remaining = signal.getitimer(signal.ITIMER_REAL)[0]
    return result.result(timeout=min(remaining or DEADLINE, DEADLINE))


class _PublicHTTPS(HTTPSConnection):
    def connect(self) -> None:
        # Pin the TCP connection to a checked address, preserving the original
        # name for TLS verification. Never resolve the name again for this GET.
        records = _resolve(self.host, self.port)
        for *_, address in records:
            ip = ip_address(address[0])
            if not ip.is_global or ip.is_multicast or ip.is_reserved:
                raise ValueError("Non-public destination")
        context = ssl.create_default_context()
        for family, kind, protocol, _, address in records:
            with socket.socket(family, kind, protocol) as raw:
                raw.settimeout(self.timeout)
                try:
                    raw.connect(address)
                except OSError:
                    continue
                self.sock = context.wrap_socket(raw, server_hostname=self.host)
                return
        raise OSError("Destination unavailable")


def _get(url: str, trace_id: str) -> tuple[int, str | None, str | None]:
    parts = urlsplit(url)
    headers = verification_headers(trace_id)
    with closing(_PublicHTTPS(parts.netloc, timeout=DEADLINE)) as conn:
        conn.request("GET", parts.path or "/", headers=headers)
        with conn.getresponse() as response:
            if response.status != 200:
                locations = response.headers.get_all("Location", [])
                location = locations[0] if len(locations) == 1 else None
                if location and location.startswith("/") and not location.startswith("//"):
                    location = f"https://{parts.netloc}{location}"
                return response.status, location, None
            sizes = response.headers.get_all("Content-Length", [])
            transfer = response.headers.get_all("Transfer-Encoding", [])
            encodings = response.headers.get_all("Content-Encoding", [])
            if (transfer and (sizes or transfer != ["chunked"])) or encodings not in ([], ["identity"]):
                raise ValueError("Unsupported response framing")
            if sizes and (len(sizes) != 1 or not sizes[0].isdecimal() or int(sizes[0]) > MAX_BYTES):
                raise ValueError("Invalid content length")
            body = response.read(MAX_BYTES + 1)
            if not body or len(body) > MAX_BYTES or (sizes and len(body) != int(sizes[0])):
                raise ValueError("Unavailable or truncated body")
            return response.status, None, hashlib.sha256(body).hexdigest()


def probe(scenario: dict, *, trace_id: str | None = None, timeout: float = DEADLINE) -> dict:
    validate_scenarios([scenario])
    started = time.monotonic()
    trace_id = trace_id or secrets.token_hex(16)
    url, target = scenario["url"], scenario["target"]
    result = {"id": scenario["id"], "verdict": "BLOCKED", "traceId": trace_id}
    try:
        with http_deadline(min(timeout, DEADLINE)):
            first, location, digest = _get(url, trace_id)
            result["first"] = first
            redirect = url != target
            follow = redirect and first == 308 and location == target
            if follow:
                # Request the configured target only. Never follow server input.
                final, _, digest = _get(target, trace_id)
            else:
                final = first
            result["finalStatus"] = final
            result["bodySha256"] = digest
            result["verdict"] = classify({
                **result, "url": url, "expected": target,
                "target": location if redirect and location else url,
                "direct308": follow, "hopCount": int(follow),
                "expectedSha256": scenario["sha256"],
            })
    except (OSError, HTTPException, ValueError, ReleaseError):
        result["verdict"] = "BLOCKED"
    result["durationMs"] = round((time.monotonic() - started) * 1000)
    return result
