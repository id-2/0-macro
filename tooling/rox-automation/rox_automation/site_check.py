"""Say whether a self-hosted Rox site works before a release, after it, and after a rollback.

Reads only, unless `--write`, `--agent-run` or `--sign-in-code` is given. It never
deploys, migrates, or changes access. Guide: docs/guides/site-check.md.
"""

from __future__ import annotations

import argparse
import base64
import binascii
from collections.abc import Callable
from dataclasses import asdict, dataclass
from datetime import datetime, timedelta, timezone
import hashlib
from http.client import HTTPException
import json
from pathlib import Path
import re
import ssl
import subprocess
import sys
import time
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode, urlsplit
from urllib.request import HTTPSHandler, ProxyHandler, Request, build_opener
import uuid

from .frontend_release import Page, ReleaseError, read_json, validate_origin, write_receipt
from .release import NoRedirects

MIGRATIONS = "crates/rox_db/rox_db_client/migrations"
CATALOG_FILES = ("extensions/index/index.json", "extensions/index/revocations.json")
CATALOG_WARNING = timedelta(days=14)
SERVICES = ("auth", "connection-gateway", "contacts", "dss", "email", "notification", "calendar", "agent-harness")
NATIVE_ORIGINS = ("tauri://localhost", "http://tauri.localhost", "https://tauri.localhost")
FOREIGN_ORIGIN = "https://example.invalid"
LOOPBACK = {"localhost", "127.0.0.1"}
BROWSER_REPORT_AGE = timedelta(hours=1)
RESPONSE_LIMIT = 16 * 1024 * 1024
SETTLE_SECONDS = 15
AGENT_SECONDS = 180
AGENT_WORD = "ROX-CHECK"
# The authentication service's own default when ROX_OWNER_EMAILS is unset.
DEFAULT_OWNER_EMAIL = "hi@rox.one"
PSQL_FLAGS = ("-X", "-q", "-A", "-t", "-v", "ON_ERROR_STOP=1")

EXIT_OK, EXIT_ROLL_BACK, EXIT_INCOMPLETE, EXIT_INVESTIGATE, EXIT_USAGE = range(5)

HOME_QUERY = """query SiteCheckHome($input: SoupInput!) {
  user { id soup(input: $input) { items { __typename } nextCursor } }
}"""

LEDGER_SQL = """SELECT coalesce(jsonb_agg(jsonb_build_object(
  'version', version, 'success', success, 'checksum', encode(checksum, 'hex')) ORDER BY version), '[]')
FROM _sqlx_migrations;"""

# An interrupted CREATE INDEX CONCURRENTLY leaves the index unusable, and a
# second migration run with IF NOT EXISTS then reports success.
BROKEN_INDEX_SQL = """SELECT coalesce(jsonb_agg(indexrelid::regclass::text ORDER BY indexrelid::regclass::text), '[]')
FROM pg_index WHERE NOT (indisvalid AND indisready);"""


class Failed(Exception):
    """The site answered, and the answer is wrong."""


class Blocked(Exception):
    """The check could not be made, which says nothing about the site."""


@dataclass
class Result:
    name: str
    status: str  # pass, warn, fail, blocked
    detail: str
    # Whether a new failure here is a reason to put the previous release back.
    rollback: bool
    # A condition of the release itself, not of the site that is live now.
    condition: bool = False
    knownBefore: bool = False


def require(condition: object, message: str) -> None:
    if not condition:
        raise Failed(message)


def one_line(value: object) -> str:
    return " ".join(str(value).split())[:200]


# Inputs


def site_origin(value: str) -> str:
    """HTTPS, or plain HTTP to this machine for a local stack."""
    parsed = urlsplit(value) if isinstance(value, str) else None
    if parsed and parsed.scheme == "http" and parsed.hostname in LOOPBACK:
        validate_origin("https" + value.removeprefix("http"))
        return value.rstrip("/")
    return validate_origin(value)


def is_public(origin: str) -> bool:
    return urlsplit(origin).hostname not in LOOPBACK


def load_config(path: Path) -> dict:
    data = read_json(path.absolute())
    unknown = set(data) - {"origin", "psql", "authEnv", "ca", "services"}
    if unknown:
        raise ReleaseError(f"Unknown configuration key: {', '.join(sorted(unknown))}")
    if "origin" not in data:
        raise ReleaseError("Configuration needs an origin")
    data["origin"] = site_origin(data["origin"])
    for key in ("psql", "authEnv", "services"):
        value = data.get(key, ["-"])
        if not (isinstance(value, list) and value and all(isinstance(item, str) and item for item in value)):
            raise ReleaseError(f"{key} must be a nonempty list of strings")
    return data


def load_baseline(path: Path, origin: str) -> dict:
    value = read_json(path.absolute())
    if value.get("phase") != "before" or not isinstance(value.get("checks"), list):
        raise ReleaseError("The baseline must be a report written by `before`")
    if value.get("origin") != origin:
        raise ReleaseError("The baseline was recorded for another site")
    return value


def require_checkout(source: Path, sha: str) -> None:
    """Migrations are compared with this checkout, so it has to be the version under test."""
    done = subprocess.run(["git", "-C", str(source), "rev-parse", "HEAD"], text=True, capture_output=True, check=False)
    if done.returncode != 0 or done.stdout.strip() != sha:
        raise ReleaseError(f"--source is not a checkout of {sha}")


def token_expiry(value: str) -> float | None:
    parts = value.split(".")
    if len(parts) != 3:
        return None
    try:
        claims = json.loads(base64.urlsafe_b64decode(parts[1] + "=" * (-len(parts[1]) % 4)))
        return float(claims["exp"])
    except (ValueError, KeyError, TypeError, binascii.Error):
        return None


@dataclass(frozen=True)
class Session:
    cookie: str
    # When its last token ends; None when no token says so.
    ends: float | None

    @property
    def expired(self) -> bool:
        return not self.cookie or self.ends is not None and self.ends <= time.time()


def load_session(path: Path, origin: str) -> Session:
    """Read a Playwright storage state. Its values never reach output or reports."""
    path = path.absolute()
    if path.stat().st_mode & 0o077:
        raise ReleaseError("The session file must be private to its owner (0600)")
    host, now = urlsplit(origin).hostname or "", time.time()
    pairs, expiries = [], []
    for cookie in read_json(path).get("cookies", []):
        domain = cookie["domain"].lstrip(".")
        if host != domain and not host.endswith("." + domain):
            continue
        name, value = cookie["name"], cookie["value"]
        if re.search(r"[\s;\x00-\x1f\x7f]", name + value):
            raise ReleaseError("The session file holds a malformed cookie")
        if 0 < cookie.get("expires", -1) < now:
            expiries.append(cookie["expires"])
            continue
        pairs.append(f"{name}={value}")
        expiry = token_expiry(value)
        if expiry is not None:
            expiries.append(expiry)
    return Session("; ".join(pairs), max(expiries, default=None))


# HTTP


@dataclass(frozen=True)
class Reply:
    status: int
    kind: str
    headers: dict[str, str]
    body: bytes

    def json(self) -> dict:
        try:
            value = json.loads(self.body)
        except ValueError as error:
            raise Failed(f"expected JSON, got {self.kind or 'nothing'}") from error
        require(isinstance(value, dict), "expected a JSON object")
        return value


class Client:
    def __init__(self, origin: str, session: Session | None, wait: float, ca: str | None = None) -> None:
        self.origin, self.session = origin, session
        self.deadline = time.monotonic() + wait
        context = ssl.create_default_context(cafile=ca)
        self.opener = build_opener(ProxyHandler({}), HTTPSHandler(context=context), NoRedirects())

    def send(self, method: str, target: str, body: object = None, *, headers: dict[str, str] | None = None,
             signed_in: bool = False, repeat: bool | None = None) -> Reply:
        """One request; reads are repeated while a service is still starting."""
        own = target.startswith("/")
        sent = {"User-Agent": "rox-site-check", "Accept-Encoding": "identity", **(headers or {})}
        if signed_in:
            if not own or self.session is None:
                raise Blocked("needs a session file")
            sent["Cookie"] = self.session.cookie
        data = body if isinstance(body, bytes) or body is None else json.dumps(body).encode()
        if data is not None:
            sent.setdefault("Content-Type", "application/json")
        request = Request(self.origin + target if own else target, data=data, headers=sent, method=method)
        repeat = method == "GET" if repeat is None else repeat
        while True:
            try:
                reply = self.once(request)
                problem = f"HTTP {reply.status}" if reply.status in (502, 503, 504) else None
            except (URLError, HTTPException, OSError) as error:
                reply, problem = None, f"no answer ({type(getattr(error, 'reason', error)).__name__})"
            if problem is None or not repeat or time.monotonic() >= self.deadline:
                break
            time.sleep(min(2, max(0, self.deadline - time.monotonic())))
        if reply is None:
            raise Failed(problem or "no answer")
        if signed_in and reply.status == 401 and self.session and self.session.expired:
            raise Blocked("the session has expired; sign in again and save a new one")
        return reply

    def once(self, request: Request) -> Reply:
        try:
            response = self.opener.open(request, timeout=30)
        except HTTPError as error:
            response = error
        with response:
            body = response.read(RESPONSE_LIMIT + 1)
            if len(body) > RESPONSE_LIMIT:
                raise Failed("the answer is too large")
            return Reply(response.status, response.headers.get_content_type(),
                         {name.lower(): value for name, value in response.headers.items()}, body)

    def data(self, method: str, target: str, body: object = None, *, expect: tuple[int, ...] = (200,),
             **options: object) -> dict:
        reply = self.send(method, target, body, signed_in=True, **options)
        require(reply.status in expect, f"HTTP {reply.status}")
        return reply.json()


# Checks that only read


def check_service(client: Client, service: str) -> str:
    reply = client.send("GET", f"/{service}/health")
    require(reply.status == 200, f"HTTP {reply.status}")
    # The web app's fallback page and an unrouted path also answer 200, so the
    # answer has to be the service's own.
    if service == "agent-harness" and not reply.body:
        # Its health answer is empty; what it tells a stranger about an unknown
        # session is not. Some versions look the session up before the sign-in.
        refused = client.send("GET", f"/agent-harness/agent-sessions/{uuid.UUID(int=0)}")
        own = refused.status == 401 or refused.status == 404 and b"agent session" in refused.body
        require(own, f"200 without a health answer, then HTTP {refused.status} that is not its own")
        return "answers"
    require(reply.body.lstrip().startswith((b"healthy", b"{")), f"200 without a health answer ({reply.kind})")
    return "answers"


def read_identity(client: Client) -> dict:
    reply = client.send("GET", "/app/bundle-manifest.json")
    require(reply.status == 200, f"manifest HTTP {reply.status}")
    manifest = reply.json()
    page = Page()
    page.feed(client.send("GET", "/app/").body.decode("utf-8", "replace"))
    require(page.builds == [str(manifest.get("bundleBuild"))], "the page and the manifest name different builds")
    return {"gitSha": manifest.get("gitSha"), "bundleBuild": manifest.get("bundleBuild")}


def check_version(client: Client, expected: dict | None, seen: list[dict]) -> str:
    served = read_identity(client)
    seen.append(served)
    shown = f"{one_line(served['gitSha'])}, build {served['bundleBuild']}"
    if expected:
        require(all(served[key] == value for key, value in expected.items()),
                f"serves {shown}; expected {one_line(', '.join(str(value) for value in expected.values()))}")
    return f"serves {shown}"


def check_app_files(client: Client) -> str:
    reply = client.send("GET", "/app/")
    require(reply.status == 200 and reply.kind == "text/html", f"HTTP {reply.status} {reply.kind}")
    page = Page()
    page.feed(reply.body.decode("utf-8", "replace"))
    require(page.modules, "the page starts no script")
    for path in page.modules:
        require(path.startswith("/app/"), "the page starts a script from another place")
        script = client.send("GET", path)
        require(script.status == 200 and "javascript" in script.kind, f"start script: HTTP {script.status} {script.kind}")
    return f"page and {len(page.modules)} start script(s) load"


def check_cross_origin(client: Client, public: bool) -> str | Result:
    for origin in (FOREIGN_ORIGIN, client.origin, *NATIVE_ORIGINS):
        for method in ("GET", "OPTIONS"):
            sent = {"Origin": origin, **({"Access-Control-Request-Method": "GET"} if method == "OPTIONS" else {})}
            headers = client.send(method, "/auth/health", headers=sent, repeat=True).headers
            allowed = headers.get("access-control-allow-origin")
            credentials = headers.get("access-control-allow-credentials") == "true"
            if origin == FOREIGN_ORIGIN:
                open_to_all = credentials and allowed in (origin, "*")
                if open_to_all and not public:
                    return Result("cross-origin access", "warn", "a local stack's proxy allows every site; not judged", True)
                require(not open_to_all, "an unknown site may read signed-in answers")
            else:
                require(allowed == origin and credentials, f"{origin} is refused ({method})")
    return "own and native apps allowed, unknown sites refused"


def check_session(client: Client) -> tuple[str, str]:
    if client.session is None:
        raise Blocked("no --session file, so nothing behind sign-in was checked")
    if client.session.expired:
        raise Blocked("the session has expired; sign in again and save a new one")
    reply = client.send("GET", "/auth/user/me", signed_in=True)
    require(reply.status == 200, f"a session that has not expired gets HTTP {reply.status}")
    user = reply.json().get("user_id")
    require(isinstance(user, str) and user, "the answer names no user")
    return "accepted", user


def check_home(client: Client) -> str:
    value = client.data("POST", "/dss/items/soup/graphql", {
        "query": HOME_QUERY, "operationName": "SiteCheckHome",
        "variables": {"input": {"initial": {"limit": 20}}}}, repeat=True)
    errors = value.get("errors")
    require(not errors, f"query refused: {one_line(errors[0].get('message') if errors else '')}")
    items = (((value.get("data") or {}).get("user") or {}).get("soup") or {}).get("items")
    require(isinstance(items, list), "no item list in the answer")
    return f"{len(items)} item(s)"


def check_list(client: Client, path: str, key: str) -> str:
    items = client.data("GET", path).get(key)
    require(isinstance(items, list), f"no {key} in the answer")
    return f"{len(items)} {key}"


def check_drive(client: Client) -> str:
    value = client.data("GET", "/dss/documents?limit=20")
    require(any(isinstance(item, list) for item in (value.get("documents"), value.get("data"),
                                                    (value.get("data") or {}).get("documents")
                                                    if isinstance(value.get("data"), dict) else None)),
            "no document list in the answer")
    return "document list loads"


def check_catalog(client: Client) -> str:
    total = client.data("GET", "/dss/extensions/catalog").get("total")
    require(isinstance(total, int) and total > 0, "empty; an expired signature looks exactly like this")
    return f"{total} extensions"


def seen_builds(suites: list[dict]) -> set[str]:
    """The served versions the browser tests noted, one per test that got that far."""
    found = set()
    for suite in suites:
        found |= seen_builds(suite.get("suites", []))
        for spec in suite.get("specs", []):
            for test in spec.get("tests", []):
                found |= {note["description"] for note in test.get("annotations", []) if note.get("type") == "served-build"}
    return found


def check_browser(path: Path | None, origin: str, served: dict | None) -> str:
    if path is None:
        raise Blocked("no --browser-report; the app may still crash on start (apps/web/tests/site-check)")
    report = read_json(path.absolute())
    try:
        made_for = report["config"]["metadata"]["siteCheckOrigin"]
        stats = report["stats"]
        started = datetime.fromisoformat(stats["startTime"].replace("Z", "+00:00"))
        expected, unexpected = int(stats["expected"]), int(stats["unexpected"])
        flaky, skipped = int(stats["flaky"]), int(stats["skipped"])
        builds = seen_builds(report["suites"])
    except (KeyError, TypeError, ValueError, AttributeError) as error:
        raise Blocked("the browser report is not from the site-check tests") from error
    if made_for != origin:
        raise Blocked("the browser report is for another site")
    if datetime.now(timezone.utc) - started > BROWSER_REPORT_AGE:
        raise Blocked("the browser report is more than an hour old")
    # A report made before the release would hide a new version that crashes.
    if served is None or builds != {f"{served['gitSha']} {served['bundleBuild']}"}:
        raise Blocked("the browser report is not about the version that is live now")
    require(unexpected == 0 and not report.get("errors"), f"{unexpected} browser check(s) failed")
    if expected == 0:
        raise Blocked("every browser check was skipped")
    return f"{expected} passed, {flaky} only on a retry, {skipped} skipped"


# Database and release conditions


def query(psql: list[str], sql: str) -> list:
    try:
        done = subprocess.run([*psql, *PSQL_FLAGS], input=f"BEGIN READ ONLY;\n{sql}\nCOMMIT;\n", text=True,
                              capture_output=True, timeout=60, check=False)
        if done.returncode != 0:
            raise Blocked(f"the database query did not run: {one_line(done.stderr)}")
        return json.loads(done.stdout.strip().splitlines()[-1])
    except (OSError, subprocess.TimeoutExpired, ValueError, IndexError) as error:
        raise Blocked(f"the database query did not run ({type(error).__name__})") from error


def check_migrations(rows: list[dict], source: Path, phase: str) -> Result:
    files = {}
    for path in (source / MIGRATIONS).glob("*.sql"):
        if not path.name.endswith(".down.sql"):
            files[int(path.name.split("_")[0])] = hashlib.sha384(path.read_bytes()).hexdigest()
    if not files:
        raise Blocked("--source has no migrations")
    applied = {row["version"]: row for row in rows}
    failed = [version for version, row in applied.items() if not row["success"]]
    changed = [version for version, row in applied.items() if version in files and row["checksum"] != files[version]]
    unknown = sorted(set(applied) - set(files))
    pending = sorted(set(files) - set(applied))
    detail = f"{len(applied)} applied, latest {max(applied, default='none')}"

    def result(status: str, text: str) -> Result:
        return Result("migrations", status, text, rollback=True, condition=True)

    if failed:
        return result("fail", f"did not finish: {failed[0]}")
    if changed:
        return result("fail", f"applied from a different file: {changed[0]} ({len(changed)} in total)")
    if unknown and phase == "rollback":
        # Migrations are not undone, so the old code has to work with the newer schema.
        return result("warn", f"the database is ahead of this version by {len(unknown)}")
    if unknown:
        return result("fail", f"the database has {len(unknown)} this source lacks, first {unknown[0]}")
    if pending and phase == "before":
        return result("pass", f"{detail}; {len(pending)} to apply, {pending[0]} to {pending[-1]}")
    if pending:
        return result("fail", f"{len(pending)} not applied, first {pending[0]}")
    return result("pass", detail)


def check_indexes(broken: list[str]) -> str:
    require(not broken, f"{len(broken)} not usable, build again: {', '.join(broken[:5])}")
    return "all usable"


def check_signature(source: Path) -> Result:
    # The server loads the catalog only while both files are valid.
    dates = []
    for name in CATALOG_FILES:
        try:
            text = read_json(source / name)["expiresAt"]
            dates.append((datetime.fromisoformat(text.replace("Z", "+00:00")), text, Path(name).name))
        except (KeyError, ValueError, AttributeError, OSError) as error:
            raise Blocked(f"{name} has no readable expiry date") from error
    expires, text, name = min(dates)
    left = expires - datetime.now(timezone.utc)
    status = "fail" if left <= timedelta(0) else "warn" if left < CATALOG_WARNING else "pass"
    detail = f"{name} expired {text}; every extension disappears" if status == "fail" else f"{name} valid until {text}, {left.days} day(s) left"
    return Result("extension catalog signature", status, detail, rollback=False, condition=True)


def service_setting(prefix: list[str], name: str) -> str | None:
    """Read one setting from the running service; `printenv` exits 1, silently, when it is unset."""
    try:
        done = subprocess.run([*prefix, name], text=True, capture_output=True, timeout=30, check=False)
    except (OSError, subprocess.TimeoutExpired) as error:
        raise Blocked(f"could not read the service settings ({type(error).__name__})") from error
    if done.returncode == 1 and not done.stderr.strip():
        return None
    if done.returncode != 0:
        raise Blocked(f"could not read the service settings: {one_line(done.stderr)}")
    return done.stdout.strip()


def pinned_key(value: str | None) -> str | None:
    """Hex of the only passkey the configured owner may use; the server ignores a malformed one too."""
    if not re.fullmatch(r"[A-Za-z0-9_-]{43}", (value or "").strip()):
        return None
    return base64.urlsafe_b64decode(value.strip() + "=").hex()


def owner_sql(emails: list[str], owner: uuid.UUID | None, pin: str | None = None) -> str:
    """Accounts the owner console admits now, and under the stricter rule.

    Stricter: login addresses count only once confirmed, and an unlinked grant
    matches a login address, no longer a handle's address or another account's.
    """
    configured = "ARRAY[" + ", ".join("'" + item.replace("'", "''") + "'" for item in emails) + "]::text[]"
    identity = f"'{owner}'::uuid" if owner else "NULL::uuid"
    key = f"AND (admitted.id <> {identity} OR sha256(w.public_key_cose) = decode('{pin}', 'hex'))" if owner and pin else ""
    return f"""SELECT to_regclass('public.owner_platform_admins') IS NOT NULL AS has_grants \\gset
\\if :has_grants
\\set grants '(SELECT account_id, lower(email) AS email FROM owner_platform_admins WHERE revoked_at IS NULL)'
\\else
\\set grants '(SELECT NULL::uuid AS account_id, ''{DEFAULT_OWNER_EMAIL}''::text AS email)'
\\endif
WITH eligible AS (
  SELECT DISTINCT a.id FROM accounts a
  JOIN account_user_links l ON l.account_id = a.id AND l.is_primary
  JOIN "User" p ON p.id = l.user_profile_id AND p.rox_user_id = l.rox_user_id AND NOT p."isAgent"
  JOIN rox_user u ON u.id = l.rox_user_id AND u.signup_confirmed
  WHERE a.status = 'active'
), addresses AS (
  SELECT l.account_id, lower(u.email) AS email, u.signup_confirmed AS confirmed, false AS handle
  FROM account_user_links l JOIN rox_user u ON u.id = l.rox_user_id WHERE coalesce(u.email, '') <> ''
  UNION ALL
  SELECT account_id, lower(normalized) || '@rox.one', true, true
  FROM handles WHERE state = 'active' AND coalesce(normalized, '') <> ''
), admitted AS (
  SELECT e.id,
    e.id IS NOT DISTINCT FROM {identity}
      OR EXISTS (SELECT 1 FROM addresses d WHERE d.account_id = e.id AND d.email = ANY({configured}))
      OR EXISTS (SELECT 1 FROM :grants g WHERE g.account_id = e.id
        OR g.email IN (SELECT email FROM addresses d WHERE d.account_id = e.id)) AS now,
    e.id IS NOT DISTINCT FROM {identity}
      OR EXISTS (SELECT 1 FROM addresses d WHERE d.account_id = e.id AND d.confirmed AND d.email = ANY({configured}))
      OR EXISTS (SELECT 1 FROM :grants g WHERE g.account_id = e.id
        OR (g.account_id IS NULL AND g.email IN (
          SELECT email FROM addresses d WHERE d.account_id = e.id AND d.confirmed AND NOT d.handle))) AS after
  FROM eligible e
)
SELECT coalesce(jsonb_agg(jsonb_build_object('account', id, 'now', now, 'after', after, 'passkey', EXISTS (
  SELECT 1 FROM webauthn_credentials w WHERE w.account_id = admitted.id AND w.revoked_at IS NULL {key})) ORDER BY id), '[]')
FROM admitted WHERE now OR after;"""


def check_owner(config: dict, owner_account: uuid.UUID | None, phase: str) -> Result:
    if "psql" not in config or "authEnv" not in config:
        raise Blocked("needs psql and authEnv in the configuration")
    raw = service_setting(config["authEnv"], "ROX_OWNER_EMAILS")
    emails = [DEFAULT_OWNER_EMAIL] if raw is None else [
        item.strip().lower() for item in raw.split(",") if "@" in item]
    try:
        owner = uuid.UUID(service_setting(config["authEnv"], "ROX_OWNER_ACCOUNT_ID") or "")
    except ValueError:
        owner = None
    pin = pinned_key(service_setting(config["authEnv"], "ROX_OWNER_PASSKEY_SHA256"))
    return judge_owners(query(config["psql"], owner_sql(emails, owner, pin)), owner_account, phase)


def judge_owners(rows: list[dict], owner_account: uuid.UUID | None, phase: str) -> Result:
    # A restored older version admits by its own rule again.
    rule, label = ("now", "owner rule") if phase == "rollback" else ("after", "stricter owner rule")
    kept = {row["account"]: row["passkey"] for row in rows if row[rule]}
    lost = [row["account"] for row in rows if row["now"] and not row["after"]] if phase == "before" else []

    def result(status: str, detail: str) -> Result:
        return Result("owner access", status, detail, rollback=False, condition=True)

    if owner_account and str(owner_account) not in kept:
        return result("fail", f"account {owner_account} is refused by the {label}")
    if not kept:
        return result("fail", f"the {label} admits nobody")
    if not any(kept.values()):
        return result("fail", f"{len(kept)} owner(s), none with a usable passkey, which owner commands need")
    if lost:
        text = f"{len(kept)} account(s) stay owners; the stricter rule drops {', '.join(lost)}"
        return result("warn" if owner_account else "fail", text)
    if owner_account and not kept[str(owner_account)]:
        return result("warn", f"account {owner_account} is an owner without a passkey; another owner has one")
    return result("pass", f"{len(kept)} owner(s) under the {label}, {sum(kept.values())} with a passkey")


# Checks that write


def discard(client: Client, what: str, *paths: str) -> str:
    """Delete test data; whatever goes wrong, say what may be left."""
    for path in paths:
        try:
            status = client.send("DELETE", path, signed_in=True).status
            problem = None if status in (200, 202, 204) else f"HTTP {status}"
        except (Failed, Blocked, ReleaseError) as error:
            problem = str(error)
        require(problem is None, f"may be left behind, delete by hand: {what} ({problem})")
    return "removed"


def discard_document(client: Client, document: str) -> str:
    return discard(client, f"document {document}", f"/dss/documents/{document}", f"/dss/documents/{document}/permanent")


def save_document(client: Client, document: str, text: str) -> str:
    path = f"/dss/documents/{document}/markdown"
    revision = client.data("GET", path)["revision"]
    client.data("PUT", path, {"expectedRevision": revision, "markdown": text})
    deadline = time.monotonic() + min(SETTLE_SECONDS, max(0.0, client.deadline - time.monotonic()))
    while text not in client.data("GET", path).get("markdown", ""):
        require(time.monotonic() < deadline, "the saved text did not come back")
        time.sleep(1)
    return "created, saved and read back"


def compare_file(client: Client, document: str, content: bytes) -> str:
    place = client.data("GET", f"/dss/documents/{document}/location_v3").get("presignedUrl")
    require(isinstance(place, str) and urlsplit(place).scheme in ("https", "http"), "no download address")
    # The address carries its own permission, so the session stays out of this request.
    reply = client.send("GET", place)
    code = re.search(rb"<Code>(\w{1,60})</Code>", reply.body)
    reason = f", {code[1].decode()}" if code else ""
    require(reply.status == 200, f"the storage refused the download (HTTP {reply.status}{reason})")
    require(reply.body == content, "the downloaded file differs")
    return "uploaded and downloaded unchanged"


def run_agent(client: Client, session: str) -> str:
    deadline = time.monotonic() + AGENT_SECONDS
    while True:
        messages = client.data("GET", f"/agent-harness/agent-sessions/{session}/log/folded").get("messages", [])
        answers = [item for item in messages if (item.get("author") or {}).get("kind") != "user"]
        ended = [item for item in answers if item.get("stop")]
        if ended:
            text = " ".join(part.get("text", "") for item in answers for part in item.get("parts", [])
                            if part.get("kind") == "text")
            require(AGENT_WORD in text, f"ended without the expected answer ({one_line(ended[-1]['stop'].get('kind'))})")
            return "started, answered and ended"
        require(time.monotonic() < deadline, f"no answer in {AGENT_SECONDS} seconds")
        time.sleep(3)


def sign_in_problem(value: dict, *, public: bool) -> str | None:
    if public and value.get("code"):
        return "the sign-in code is returned to whoever asks for it; anyone can sign in as anyone"
    return None


# Running


class Run:
    def __init__(self, phase: str) -> None:
        self.phase = phase
        self.results: list[Result] = []

    def add(self, name: str, check: Callable[[], object], *, rollback: bool = True, condition: bool = False) -> object:
        """Record one check; returns what it hands on, or None when it did not pass."""
        value = None
        try:
            outcome = check()
            if isinstance(outcome, Result):
                self.results.append(outcome)
                return outcome
            detail, value = outcome if isinstance(outcome, tuple) else (outcome, True)
            self.results.append(Result(name, "pass", str(detail), rollback, condition))
        except Blocked as error:
            self.results.append(Result(name, "blocked", str(error), rollback, condition))
        except (Failed, ReleaseError) as error:
            self.results.append(Result(name, "fail", str(error), rollback, condition))
        except (KeyError, TypeError, AttributeError, ValueError, IndexError) as error:
            self.results.append(Result(name, "fail", f"unexpected answer ({type(error).__name__})", rollback, condition))
        return value

    def verdict(self) -> tuple[int, str]:
        failures = [item for item in self.results if item.status == "fail"]
        if self.phase == "before":
            if any(item.condition for item in failures):
                return EXIT_ROLL_BACK, "DO NOT RELEASE: a condition of the release is not met."
        elif any(item.rollback and not item.knownBefore for item in failures):
            if self.phase == "rollback":
                return EXIT_ROLL_BACK, "ROLLBACK DID NOT RESTORE the site: keep it out of use and investigate."
            return EXIT_ROLL_BACK, "ROLL BACK: something that has to work does not."
        blocked = [item.name for item in self.results if item.status == "blocked"]
        if failures:
            text = "INVESTIGATE: " + ("the live site is already broken in places; the release has to fix or keep that."
                                      if self.phase == "before" else "no reason to roll back, but not healthy either.")
            return EXIT_INVESTIGATE, text + (f" Not checked: {', '.join(blocked)}." if blocked else "")
        if blocked:
            return EXIT_INCOMPLETE, f"INCOMPLETE: not checked: {', '.join(blocked)}."
        return EXIT_OK, "READY to release." if self.phase == "before" else "WORKS."


def run_writes(run: Run, client: Client) -> None:
    name = f"Site check {uuid.uuid4()}"

    def create(send: Callable[[], dict]) -> tuple[str, str]:
        try:
            return "created", send()["documentId"]
        except (Failed, KeyError) as error:
            # The service may have stored it before the answer was lost.
            raise Failed(f'{error}; look for a leftover named "{name}"') from error

    created = run.add("document create", lambda: create(lambda: client.data(
        "POST", "/dss/documents/create_markdown", {"documentName": name, "markdown": "Site check", "skipHistory": True})))
    if created:
        run.add("document save", lambda: save_document(client, str(created), name))
        run.add("document cleanup", lambda: discard_document(client, str(created)), rollback=False)
    content = name.encode()
    uploaded = run.add("drive upload", lambda: create(lambda: client.data(
        "POST", "/dss/documents/upload?" + urlencode({"fileName": f"{name}.txt"}), content,
        headers={"Content-Type": "application/octet-stream"})))
    if uploaded:
        run.add("drive file", lambda: compare_file(client, str(uploaded), content))
        run.add("drive cleanup", lambda: discard_document(client, str(uploaded)), rollback=False)


def run_agent_check(run: Run, client: Client) -> None:
    def start() -> tuple[str, str]:
        reply = client.send("POST", "/agent-harness/agent-sessions", {
            "prompt": f"Site check. Use no tools. Reply with exactly: {AGENT_WORD}"}, signed_in=True)
        if reply.status == 402:
            raise Blocked("the account has no agent allowance left")
        require(reply.status == 201, f"HTTP {reply.status}")
        return "started", reply.json()["session"]["id"]

    # A provider outage looks the same as a broken release here, so a person decides.
    session = run.add("agent start", start, rollback=False)
    if session:
        run.add("agent run", lambda: run_agent(client, str(session)), rollback=False)
        run.add("agent cleanup", lambda: discard(
            client, f"agent session {session}", f"/agent-harness/agent-sessions/{session}"), rollback=False)


def request_code(client: Client, user: str) -> str:
    # The address comes from the session: any other could create a new account.
    reply = client.send("POST", "/auth/login/passwordless", {
        "email": user.rsplit("|", 1)[-1], "redirect_uri": f"{client.origin}/app"})
    if reply.status == 202:
        raise Blocked("this account signs in through an identity provider and gets no code")
    require(reply.status == 200, f"HTTP {reply.status}")
    problem = sign_in_problem(reply.json(), public=is_public(client.origin))
    require(problem is None, problem or "")
    return "requested; confirm by hand that the email arrives"


def execute(arguments: argparse.Namespace) -> int:
    config = load_config(arguments.config)
    origin, phase, source = config["origin"], arguments.phase, arguments.source.absolute()
    baseline = load_baseline(arguments.baseline, origin) if arguments.baseline else None
    session = load_session(arguments.session, origin) if arguments.session else None
    expected = None
    if phase == "release":
        require_checkout(source, arguments.expect)
        expected = {"gitSha": arguments.expect}
    elif phase == "rollback":
        expected = (baseline or {}).get("served")
        if not expected:
            raise ReleaseError("The baseline does not say which version was live before the release")
        # Some builds carry a text label; those cannot be matched to a checkout.
        if re.fullmatch(r"[0-9a-f]{40}", str(expected["gitSha"])):
            require_checkout(source, expected["gitSha"])

    client = Client(origin, session, arguments.wait, config.get("ca"))
    run = Run(phase)
    for service in config.get("services", SERVICES):
        run.add(f"service {service}", lambda: check_service(client, service))
    seen: list[dict] = []
    run.add("served version", lambda: check_version(client, expected, seen))
    served = seen[0] if seen else None
    run.add("app files", lambda: check_app_files(client))
    run.add("cross-origin access", lambda: check_cross_origin(client, is_public(origin)))

    user = run.add("session", lambda: check_session(client))
    behind_sign_in = (
        ("home data", lambda: check_home(client), True),
        ("drive list", lambda: check_drive(client), True),
        ("mail accounts", lambda: check_list(client, "/email/email/links", "links"), True),
        ("extension catalog", lambda: check_catalog(client), False),
    )
    for name, check, rollback in behind_sign_in:
        if user:
            run.add(name, check, rollback=rollback)
        else:
            run.results.append(Result(name, "blocked", "needs an accepted session", rollback))

    def migrations() -> Result:
        if "psql" not in config:
            raise Blocked("needs psql in the configuration")
        return check_migrations(query(config["psql"], LEDGER_SQL), source, phase)

    def indexes() -> str:
        if "psql" not in config:
            raise Blocked("needs psql in the configuration")
        return check_indexes(query(config["psql"], BROKEN_INDEX_SQL))

    run.add("migrations", migrations, condition=True)
    # Queries still answer without the index, only slowly, so this is no reason to roll back.
    run.add("database indexes", indexes, rollback=False, condition=True)
    run.add("extension catalog signature", lambda: check_signature(source), rollback=False, condition=True)
    # Access is repaired in the owner console or its settings, not by a rollback.
    run.add("owner access", lambda: check_owner(config, arguments.owner_account, phase), rollback=False, condition=True)
    if phase != "before":
        run.add("browser", lambda: check_browser(arguments.browser_report, origin, served))
    writes = ((arguments.write, "document create", lambda: run_writes(run, client)),
              (arguments.agent_run, "agent start", lambda: run_agent_check(run, client)),
              (arguments.sign_in_code, "sign-in code",
               lambda: run.add("sign-in code", lambda: request_code(client, str(user)))))
    for wanted, name, start in writes:
        if wanted and user:
            start()
        elif wanted:
            run.results.append(Result(name, "blocked", "needs an accepted session", True))

    known = {item["name"] for item in (baseline or {}).get("checks", []) if item["status"] == "fail"}
    if phase != "before":
        for item in run.results:
            item.knownBefore = item.status == "fail" and item.name in known
    code, text = run.verdict()
    write_receipt(arguments.report.absolute(), {
        "phase": phase, "origin": origin, "checkedAt": datetime.now(timezone.utc).isoformat(),
        "served": served, "exitCode": code, "verdict": text,
        "checks": [asdict(item) for item in run.results]})
    width = max(len(item.name) for item in run.results)
    for item in run.results:
        note = " (failed before the release too)" if item.knownBefore else ""
        print(f"{item.status.upper():<8}{item.name:<{width + 2}}{item.detail}{note}")
    print(text)
    return code


class Parser(argparse.ArgumentParser):
    def error(self, message: str) -> None:  # argparse exits 2, which here means "incomplete"
        self.print_usage(sys.stderr)
        self.exit(EXIT_USAGE, f"{self.prog}: {message}\n")


def main(argv: list[str] | None = None) -> int:
    parser = Parser(prog="python3 -m rox_automation.site_check", description=__doc__.splitlines()[0])
    phases = parser.add_subparsers(dest="phase", required=True, parser_class=Parser)
    for phase, text in (("before", "record the live site and check the conditions of a release"),
                        ("release", "check the site after a release"),
                        ("rollback", "check the site after a rollback")):
        command = phases.add_parser(phase, help=text)
        command.add_argument("--config", type=Path, required=True)
        command.add_argument("--source", type=Path, required=True, help="checkout of the version that is or will be live")
        command.add_argument("--report", type=Path, required=True, help="where to write the JSON report")
        command.add_argument("--session", type=Path, help="Playwright storage state of a signed-in test account (0600)")
        command.add_argument("--wait", type=float, default=120, help="seconds to let services start")
        command.add_argument("--owner-account", type=uuid.UUID, help="account that must stay an owner")
        command.add_argument("--write", action="store_true", help="create, save and delete a test document and file")
        command.add_argument("--agent-run", action="store_true", help="run one agent turn (costs money)")
        command.add_argument("--sign-in-code", action="store_true", help="email a sign-in code to the session's account")
        if phase == "before":
            command.set_defaults(baseline=None)
            continue
        command.add_argument("--baseline", type=Path, required=phase == "rollback", help="report written by `before`")
        command.add_argument("--browser-report", type=Path)
        if phase == "release":
            command.add_argument("--expect", required=True, help="commit that must be live")
    try:
        return execute(parser.parse_args(argv))
    except SystemExit as error:
        return int(error.code or 0)
    except (ReleaseError, OSError) as error:
        print(f"site check: {error}", file=sys.stderr)
        return EXIT_USAGE


if __name__ == "__main__":
    sys.exit(main())
