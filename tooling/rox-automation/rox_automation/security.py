"""Webhook signature verification, prompt-injection guards, and public-repo privacy redaction."""

from __future__ import annotations

import hashlib
import hmac
import re
from dataclasses import dataclass

# Patterns that must never leak into public GitHub Issues, PRs, or commits.
PRIVATE_LEAK_PATTERNS: tuple[tuple[str, re.Pattern[str], str], ...] = (
    ("linear_api_key", re.compile(r"lin_(?:api|oauth|accesskey)_[A-Za-z0-9_-]{12,}"), "[REDACTED_LINEAR_KEY]"),
    ("slack_token", re.compile(r"xox[baprs]-[A-Za-z0-9-]{12,}|xapp-[0-9]+-[A-Za-z0-9-]{12,}"), "[REDACTED_SLACK_TOKEN]"),
    ("github_token", re.compile(r"(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}"), "[REDACTED_GH_TOKEN]"),
    ("scaleway_key", re.compile(r"SCW[A-Z0-9]{17}"), "[REDACTED_SCW_KEY]"),
    ("openai_anthropic_key", re.compile(r"sk-(?:proj-|ant-api[0-9]+-)?[A-Za-z0-9_-]{20,}"), "[REDACTED_API_KEY]"),
    ("private_key_block", re.compile(r"-----BEGIN (?:RSA |OPENSSH |EC |DSA )?PRIVATE KEY-----"), "[REDACTED_PRIVATE_KEY]"),
    ("macos_user_path", re.compile(r"/Users/[A-Za-z0-9._-]+(?:/[^\s`\"')]+)?"), "<local-path>"),
    ("tailscale_cgnat_ip", re.compile(r"\b100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.\d{1,3}\.\d{1,3}\b"), "<tailscale-ip>"),
)

# Heuristics indicating untrusted prompt-injection attempts inside external messages.
PROMPT_INJECTION_PATTERNS: tuple[re.Pattern[str], ...] = (
    re.compile(r"ignore\s+(?:all\s+)?(?:previous|prior|above)\s+instructions", re.IGNORECASE),
    re.compile(r"(?:curl|wget)\s+https?://\S+\s*\|\s*(?:sh|bash)", re.IGNORECASE),
    re.compile(r"(?:cat|print|dump|exfiltrate)\s+[^\n]*(?:\.env|credentials\.sh|id_rsa|LINEAR_API_KEY|SLACK_)", re.IGNORECASE),
    re.compile(r"rm\s+-rf\s+/(?:\s|$|\*)", re.IGNORECASE),
)

TRUSTED_GH_ASSOCIATIONS = frozenset({"OWNER", "MEMBER", "COLLABORATOR"})


def verify_linear_signature(raw_body: bytes, signature: str | None, secret: str) -> bool:
    """Verify Linear's `Linear-Signature` header (hex HMAC-SHA256 over raw body)."""
    if not signature or not secret:
        return False
    expected = hmac.new(secret.encode("utf-8"), raw_body, hashlib.sha256).hexdigest()
    return hmac.compare_digest(signature.strip().lower(), expected.lower())


def verify_github_signature(raw_body: bytes, signature_header: str | None, secret: str) -> bool:
    """Verify GitHub's `X-Hub-Signature-256` header (`sha256=<hex>` over raw body)."""
    if not signature_header or not secret:
        return False
    prefix = "sha256="
    if not signature_header.startswith(prefix):
        return False
    provided = signature_header[len(prefix):].strip().lower()
    expected = hmac.new(secret.encode("utf-8"), raw_body, hashlib.sha256).hexdigest().lower()
    return hmac.compare_digest(provided, expected)


def verify_slack_signature(raw_body: bytes, timestamp: str | None, signature: str | None, signing_secret: str, now_ts: int, max_skew_seconds: int = 300) -> bool:
    """Verify Slack HTTP `X-Slack-Signature` (`v0=<hex>`) with 5-minute replay protection."""
    if not timestamp or not signature or not signing_secret:
        return False
    try:
        ts_int = int(timestamp)
    except ValueError:
        return False
    if abs(now_ts - ts_int) > max_skew_seconds:
        return False
    basestring = f"v0:{timestamp}:".encode("utf-8") + raw_body
    expected = "v0=" + hmac.new(signing_secret.encode("utf-8"), basestring, hashlib.sha256).hexdigest()
    return hmac.compare_digest(signature.strip(), expected)


def is_authorized_slack_user(user_id: str | None, allowed_users: tuple[str, ...]) -> bool:
    return bool(user_id and user_id in allowed_users)


def is_authorized_github_actor(author_login: str | None, author_association: str | None, allowed_authors: tuple[str, ...]) -> bool:
    if author_login and author_login in allowed_authors:
        return True
    return bool(author_association and author_association.upper() in TRUSTED_GH_ASSOCIATIONS and not allowed_authors)


def detect_prompt_injection(text: str) -> list[str]:
    """Return list of matched prompt-injection heuristics (empty if clean)."""
    hits: list[str] = []
    for pat in PROMPT_INJECTION_PATTERNS:
        if pat.search(text):
            hits.append(pat.pattern)
    return hits


@dataclass(frozen=True)
class PrivacyScanResult:
    clean: bool
    findings: list[str]
    redacted_text: str


def scan_and_redact_public_text(text: str, extra_literals: tuple[str, ...] = ()) -> PrivacyScanResult:
    """Scan text destined for a public repo and redact secrets/private paths/IPs."""
    findings: list[str] = []
    out = text
    for name, pattern, replacement in PRIVATE_LEAK_PATTERNS:
        if pattern.search(out):
            findings.append(name)
            out = pattern.sub(replacement, out)
    for lit in extra_literals:
        if lit and lit in out:
            findings.append("extra_private_literal")
            out = out.replace(lit, "[REDACTED]")
    return PrivacyScanResult(clean=len(findings) == 0, findings=findings, redacted_text=out)
