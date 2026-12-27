"""The site check against a local stand-in site with one fault injected at a time."""

import base64
import uuid
from contextlib import redirect_stdout
from datetime import datetime, timedelta, timezone
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest

from rox_automation import site_check
from rox_automation.frontend_release import ReleaseError

SHA = "a" * 40
OLD_SHA = "b" * 40
ACCOUNT = "11111111-1111-4111-8111-111111111111"
OTHER = "22222222-2222-4222-8222-222222222222"
SECRET = "session-secret-value"
NATIVE = {"tauri://localhost", "http://tauri.localhost", "https://tauri.localhost"}


def jwt(expires: datetime) -> str:
    part = base64.urlsafe_b64encode(json.dumps({"exp": int(expires.timestamp())}).encode()).decode().rstrip("=")
    return f"e30.{part}.{SECRET}"


class Site:
    """An in-memory site. `faults` names what is broken; `writes` records every mutation."""

    def __init__(self) -> None:
        self.faults: set[str] = set()
        self.sha, self.build = SHA, 17
        self.documents: dict[str, str] = {}
        self.uploads: dict[str, bytes] = {}
        self.writes: list[str] = []
        self.download_cookies: list[str | None] = []
        self.health_failures = 0
        site = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_: object) -> None:
                pass

            def handle_any(self) -> None:
                size = int(self.headers.get("Content-Length") or 0)
                site.handle(self, self.command, self.path, self.rfile.read(size))

            do_GET = do_OPTIONS = do_POST = do_PUT = do_DELETE = handle_any

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.origin = f"http://127.0.0.1:{self.server.server_port}"
        threading.Thread(target=self.server.serve_forever, args=(0.01,), daemon=True).start()

    def close(self) -> None:
        self.server.shutdown()
        self.server.server_close()

    def handle(self, request: BaseHTTPRequestHandler, method: str, target: str, body: bytes) -> None:
        path = target.split("?")[0]
        origin = request.headers.get("Origin")
        headers = {}
        if origin and "cors" not in self.faults and origin in NATIVE | {self.origin} or origin and "any-origin" in self.faults:
            headers = {"Access-Control-Allow-Origin": origin, "Access-Control-Allow-Credentials": "true"}
        if method not in ("GET", "OPTIONS"):
            self.writes.append(f"{method} {path}")

        def reply(status: int, value: object, kind: str = "application/json") -> None:
            data = value if isinstance(value, bytes) else (
                value if isinstance(value, str) else json.dumps(value)).encode()
            request.send_response(status)
            for name, content in {**headers, "Content-Type": kind, "Content-Length": str(len(data))}.items():
                request.send_header(name, content)
            request.end_headers()
            request.wfile.write(data)

        page = (f'<html><head><meta name="rox-bundle-build" content="{self.build}">'
                '<script type="module" src="/app/assets/index-1.js"></script></head></html>')
        if path.endswith("/health"):
            service = path.split("/")[1]
            if service not in site_check.SERVICES:
                return reply(404, "")
            if self.health_failures:
                self.health_failures -= 1
                return reply(502, "")
            if f"health:{service}" in self.faults:
                return reply(200, page, "text/html")
            return reply(200, "" if service == "agent-harness" else "healthy", "text/plain")
        if path == "/app/":
            return reply(200, page, "text/html")
        if path == "/app/bundle-manifest.json":
            build = 99 if "manifest" in self.faults else self.build
            return reply(200, {"gitSha": self.sha, "bundleBuild": build, "appVersion": "1.0.0"})
        if path == "/app/assets/index-1.js":
            if "entry" in self.faults:
                return reply(200, page, "text/html")
            return reply(200, "export {}", "text/javascript")
        if path.startswith("/files/"):
            self.download_cookies.append(request.headers.get("Cookie"))
            content = self.uploads[path.split("/")[-1]]
            if "storage-refuses" in self.faults:
                return reply(403, "<Error><Code>SignatureDoesNotMatch</Code></Error>", "application/xml")
            return reply(200, b"other" if "drive" in self.faults else content, "application/octet-stream")

        if path.startswith("/agent-harness/agent-sessions/0000") and "unrouted-agents" in self.faults:
            return reply(200, "")
        if path.startswith("/agent-harness/agent-sessions/0000") and "agents-not-found" in self.faults:
            return reply(404, {"message": "Not found: agent session"})
        if path.startswith("/agent-harness/agent-sessions/0000") and "proxy-not-found" in self.faults:
            return reply(404, {"message": "no route"})
        if "expires-midway" in self.faults and path == "/dss/documents":
            return reply(401, {})
        if SECRET not in (request.headers.get("Cookie") or "") and path != "/auth/login/passwordless":
            return reply(401, {"message": "no session"})
        if "session" in self.faults:
            return reply(401, {"message": "rejected"})
        parts = path.strip("/").split("/")
        if path == "/auth/user/me":
            return reply(200, {"user_id": "rox|person@example.com", "permissions": []})
        if path == "/auth/login/passwordless":
            return reply(202, {}) if "sso" in self.faults else reply(200, {})
        if path == "/dss/items/soup/graphql":
            if "home" in self.faults:
                return reply(200, {"data": None, "errors": [{"message": "Unknown field \"body\""}]})
            return reply(200, {"data": {"user": {"id": "1", "soup": {"items": [], "nextCursor": None}}}})
        if path == "/dss/documents":
            return reply(500, {}) if "documents" in self.faults else reply(200, {"documents": []})
        if path == "/email/email/links":
            return reply(500, {}) if "mail" in self.faults else reply(200, {"links": []})
        if path == "/dss/extensions/catalog":
            empty = "catalog" in self.faults
            return reply(200, {"items": [] if empty else [{}], "shown": 0 if empty else 1, "total": 0 if empty else 1})
        if path == "/dss/documents/create_markdown":
            self.documents["doc-1"] = json.loads(body)["markdown"]
            return reply(200, {"documentId": "doc-1", "documentMetadata": {}, "token": SECRET})
        if path == "/dss/documents/doc-1/markdown" and method == "PUT":
            if "save" not in self.faults:
                self.documents["doc-1"] = json.loads(body)["markdown"]
            return reply(200, {"changed": True, "revision": "r2"})
        if path == "/dss/documents/doc-1/markdown":
            return reply(200, {"markdown": self.documents["doc-1"], "revision": "r1"})
        if path == "/dss/documents/upload":
            self.uploads["file-1"] = body
            return reply(200, {"documentId": "file-1", "sizeBytes": len(body)})
        if path == "/dss/documents/file-1/location_v3":
            place = "https://[bad/x" if "address" in self.faults else f"{self.origin}/files/file-1"
            return reply(200, {"type": "presignedUrl", "presignedUrl": place})
        if method == "DELETE" and parts[:2] == ["dss", "documents"]:
            if "cleanup-hangup" in self.faults:
                return request.connection.close()
            if "cleanup" in self.faults:
                return reply(500, {})
            if parts[-1] == "permanent":
                self.documents.pop(parts[2], None)
                self.uploads.pop(parts[2], None)
            return reply(200, {})
        if path == "/agent-harness/agent-sessions" and method == "POST":
            if "quota" in self.faults:
                return reply(402, {})
            return reply(201, {"session": {"id": "run-1", "status": "running"}})
        if path == "/agent-harness/agent-sessions/run-1/log/folded":
            text = "" if "agent" in self.faults else "ROX-CHECK"
            return reply(200, {"messages": [
                {"author": {"kind": "user"}, "parts": [{"kind": "text", "text": "Reply with ROX-CHECK"}]},
                {"author": {"kind": "agent"}, "stop": {"kind": "end_turn"}, "parts": [{"kind": "text", "text": text}]},
            ]})
        if path == "/agent-harness/agent-sessions/run-1" and method == "DELETE":
            return reply(204, b"")
        return reply(404, {})


FAKE_PSQL = """#!{python}
import json, sys
state = json.load(open({state!r}))
query = sys.stdin.read()
open({log!r}, "a").write(query)
if state.get("down"):
    sys.stderr.write("could not connect\\n"); sys.exit(2)
kind = "owners" if "owner_platform_admins" in query else "indexes" if "pg_index" in query else "migrations"
print(json.dumps(state[kind]))
"""

FAKE_ENV = """#!{python}
import json, sys
value = json.load(open({state!r})).get("env", {{}}).get(sys.argv[1])
if value is None: sys.exit(1)
print(value)
"""


class SiteCheckCase(unittest.TestCase):
    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.site = Site()
        self.addCleanup(self.site.close)
        self.source = self.root / "source"
        migrations = self.source / site_check.MIGRATIONS
        migrations.mkdir(parents=True)
        (migrations / "1_first.sql").write_text("SELECT 1;\n")
        (migrations / "2_second.up.sql").write_text("SELECT 2;\n")
        (migrations / "2_second.down.sql").write_text("SELECT 0;\n")
        self.write_index(datetime.now(timezone.utc) + timedelta(days=60))
        for command in (["init", "-q"], ["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-q", "--allow-empty", "-m", "t"]):
            subprocess.run(["git", "-C", str(self.source), *command], check=True, env={**os.environ, "GIT_CONFIG_GLOBAL": "/dev/null"})
        self.sha = subprocess.run(["git", "-C", str(self.source), "rev-parse", "HEAD"], check=True, text=True,
                                  capture_output=True).stdout.strip()
        self.site.sha = self.sha
        self.state = {"env": {}, "migrations": self.ledger("1_first.sql", "2_second.up.sql"),
                      "owners": [self.owner(ACCOUNT)], "indexes": []}
        self.psql = self.script("psql", FAKE_PSQL)
        self.printenv = self.script("printenv", FAKE_ENV)
        self.config = {"origin": self.site.origin, "psql": [str(self.psql)], "authEnv": [str(self.printenv)]}
        self.session = self.write_session(datetime.now(timezone.utc) + timedelta(hours=1))

    def script(self, name: str, text: str) -> Path:
        path = self.root / name
        path.write_text(text.format(python=sys.executable, state=str(self.root / "state.json"),
                                    log=str(self.root / "sql.log")))
        path.chmod(0o700)
        return path

    def write_index(self, expires: datetime, revocations: datetime | None = None) -> None:
        for name, date in zip(site_check.CATALOG_FILES, (expires, revocations or expires), strict=True):
            path = self.source / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps({"expiresAt": date.strftime("%Y-%m-%dT%H:%M:%SZ")}))

    def ledger(self, *names: str) -> list[dict]:
        folder = self.source / site_check.MIGRATIONS
        return [{"version": int(name.split("_")[0]), "success": True,
                 "checksum": hashlib.sha384((folder / name).read_bytes()).hexdigest()} for name in names]

    @staticmethod
    def owner(account: str, now: bool = True, after: bool = True, passkey: bool = True) -> dict:
        return {"account": account, "now": now, "after": after, "passkey": passkey}

    def write_session(self, expires: datetime) -> Path:
        path = self.root / "session.json"
        path.write_text(json.dumps({"origins": [], "cookies": [
            {"name": "access", "value": jwt(expires), "domain": "127.0.0.1", "path": "/", "expires": -1, "secure": False},
            {"name": "elsewhere", "value": "not-ours", "domain": "example.com", "path": "/", "expires": -1, "secure": False},
        ]}))
        path.chmod(0o600)
        return path

    def browser_report(self, build: str | None = None, **stats: object) -> Path:
        path = self.root / "browser.json"
        path.write_text(json.dumps({
            "config": {"metadata": {"siteCheckOrigin": self.site.origin}},
            "stats": {"expected": 4, "unexpected": 0, "flaky": 0, "skipped": 0,
                      "startTime": datetime.now(timezone.utc).isoformat().replace("+00:00", "Z"), **stats},
            "suites": [{"suites": [{"specs": [{"tests": [{"annotations": [
                {"type": "served-build", "description": build or f"{self.site.sha} {self.site.build}"}]}]}]}]}],
        }))
        return path

    def run_check(self, *arguments: str, session: bool = True, browser: bool = True) -> tuple[int, dict, str]:
        (self.root / "state.json").write_text(json.dumps(self.state))
        (self.root / "config.json").write_text(json.dumps(self.config))
        report = self.root / f"report-{len(list(self.root.glob('report-*')))}.json"
        command = [arguments[0], "--config", str(self.root / "config.json"), "--source", str(self.source),
                   "--report", str(report), "--wait", "0", *arguments[1:]]
        if session:
            command += ["--session", str(self.session)]
        if browser and arguments[0] != "before":
            command += ["--browser-report", str(self.browser_report())]
        output = io.StringIO()
        with redirect_stdout(output):
            code = site_check.main(command)
        self.report_path = report
        value = json.loads(report.read_text())
        self.assertNotIn(SECRET, output.getvalue() + report.read_text())
        self.assertNotIn("person@example.com", output.getvalue() + report.read_text())
        return code, {item["name"]: item for item in value["checks"]}, output.getvalue()

    def release(self, *arguments: str, **options: bool) -> tuple[int, dict, str]:
        return self.run_check("release", "--expect", self.sha, *arguments, **options)


class ReadOnlyTests(SiteCheckCase):
    def test_a_working_site_passes_without_writing(self) -> None:
        code, checks, output = self.release()
        self.assertEqual((code, {item["status"] for item in checks.values()}), (0, {"pass"}), output)
        # The GraphQL read is a POST; nothing else may leave a mark.
        self.assertEqual(self.site.writes, ["POST /dss/items/soup/graphql"])

    def test_each_broken_part_asks_for_a_rollback(self) -> None:
        for fault, name in (("health:dss", "service dss"), ("manifest", "served version"), ("entry", "app files"),
                            ("session", "session"), ("home", "home data"), ("documents", "drive list"),
                            ("mail", "mail accounts"), ("cors", "cross-origin access")):
            with self.subTest(fault):
                self.site.faults = {fault}
                code, checks, output = self.release()
                self.assertEqual((code, checks[name]["status"]), (1, "fail"), output)
                self.assertIn("ROLL BACK", output)

    def test_a_different_version_than_released_asks_for_a_rollback(self) -> None:
        self.site.sha = OLD_SHA
        code, checks, _ = self.release()
        self.assertEqual((code, checks["served version"]["status"]), (1, "fail"))

    def test_an_empty_answer_from_an_unrouted_agent_service_is_not_health(self) -> None:
        for fault in ("unrouted-agents", "proxy-not-found"):
            with self.subTest(fault):
                self.site.faults = {fault}
                self.assertEqual(self.release()[1]["service agent-harness"]["status"], "fail")

    def test_an_agent_service_that_looks_the_session_up_first_is_healthy(self) -> None:
        self.site.faults = {"agents-not-found"}
        code, checks, _ = self.release()
        self.assertEqual((code, checks["service agent-harness"]["status"]), (0, "pass"))

    def test_an_unknown_site_may_not_read_answers_on_a_public_site(self) -> None:
        self.site.faults = {"any-origin"}
        client = site_check.Client(self.site.origin, None, 0)
        with self.assertRaisesRegex(site_check.Failed, "unknown site"):
            site_check.check_cross_origin(client, public=True)
        # A local stack's proxy does that on purpose.
        code, checks, _ = self.release()
        self.assertEqual((code, checks["cross-origin access"]["status"]), (0, "warn"))

    def test_a_session_that_ends_during_the_check_is_incomplete(self) -> None:
        self.site.faults = {"expires-midway"}
        client = site_check.Client(self.site.origin, site_check.Session(f"access={SECRET}", 1.0), 0)
        with self.assertRaisesRegex(site_check.Blocked, "expired"):
            site_check.check_drive(client)

    def test_an_empty_catalog_is_investigated_not_rolled_back(self) -> None:
        self.site.faults = {"catalog"}
        code, checks, _ = self.release()
        self.assertEqual((code, checks["extension catalog"]["status"]), (3, "fail"))

    def test_waits_for_services_that_are_still_starting(self) -> None:
        self.site.health_failures = 2
        code, _, output = self.release("--wait", "30")
        self.assertEqual(code, 0, output)

    def test_missing_or_expired_session_is_incomplete_not_broken(self) -> None:
        code, checks, _ = self.release(session=False)
        self.assertEqual((code, checks["session"]["status"]), (2, "blocked"))
        self.session = self.write_session(datetime.now(timezone.utc) - timedelta(minutes=1))
        code, checks, output = self.release()
        self.assertEqual((code, checks["session"]["status"], checks["home data"]["status"]), (2, "blocked", "blocked"), output)

    def test_a_session_other_people_can_read_is_refused(self) -> None:
        self.session.chmod(0o644)
        with self.assertRaisesRegex(ReleaseError, "0600"):
            site_check.load_session(self.session, self.site.origin)

    def test_missing_failed_stale_or_foreign_browser_report(self) -> None:
        self.assertEqual(self.release(browser=False)[0], 2)
        cases = (({"unexpected": 1}, 1), ({"build": f"{OLD_SHA} 5"}, 2), ({"expected": 0, "skipped": 4}, 2), ({"startTime": "2020-01-01T00:00:00Z"}, 2))
        for stats, expected in cases:
            with self.subTest(stats):
                path = self.browser_report(**stats)
                self.assertEqual(self.release("--browser-report", str(path), browser=False)[0], expected)
        value = json.loads(self.browser_report().read_text())
        value["config"]["metadata"]["siteCheckOrigin"] = "https://elsewhere.example"
        path = self.root / "foreign.json"
        path.write_text(json.dumps(value))
        self.assertEqual(self.release("--browser-report", str(path), browser=False)[0], 2)


class BaselineTests(SiteCheckCase):
    def test_a_failure_older_than_the_release_is_investigated(self) -> None:
        self.site.faults = {"mail"}
        self.run_check("before")
        code, checks, output = self.release("--baseline", str(self.report_path))
        self.assertEqual((code, checks["mail accounts"]["knownBefore"]), (3, True), output)

    def test_a_new_failure_beside_a_known_one_still_rolls_back(self) -> None:
        self.site.faults = {"mail"}
        self.run_check("before")
        self.site.faults = {"mail", "home"}
        self.assertEqual(self.release("--baseline", str(self.report_path))[0], 1)

    def test_rollback_expects_the_version_recorded_before_the_release(self) -> None:
        self.site.sha, self.site.build = "a-text-label", 5
        self.run_check("before")
        baseline = str(self.report_path)
        self.state["migrations"].append({"version": 3, "success": True, "checksum": "00"})
        code, checks, output = self.run_check("rollback", "--baseline", baseline)
        self.assertEqual((code, checks["migrations"]["status"]), (0, "warn"), output)
        self.site.sha, self.site.build = self.sha, 17
        code, _, output = self.run_check("rollback", "--baseline", baseline)
        self.assertEqual(code, 1)
        self.assertIn("ROLLBACK DID NOT RESTORE", output)

    def test_baseline_of_another_site_is_refused(self) -> None:
        self.run_check("before")
        value = json.loads(self.report_path.read_text())
        value["origin"] = "https://elsewhere.example"
        other = self.root / "other.json"
        other.write_text(json.dumps(value))
        with self.assertRaisesRegex(ReleaseError, "another site"):
            site_check.load_baseline(other, self.site.origin)


class BeforeReleaseTests(SiteCheckCase):
    def test_ready_reports_the_migrations_the_release_will_apply(self) -> None:
        self.state["migrations"] = self.ledger("1_first.sql")
        code, checks, output = self.run_check("before")
        self.assertEqual((code, checks["migrations"]["status"]), (0, "pass"), output)
        self.assertIn("1 to apply", checks["migrations"]["detail"])
        self.assertIn("READY", output)

    def test_after_the_release_a_pending_migration_fails(self) -> None:
        self.state["migrations"] = self.ledger("1_first.sql")
        code, checks, _ = self.release()
        self.assertEqual((code, checks["migrations"]["status"]), (1, "fail"))

    def test_changed_failed_or_unknown_migrations_block_the_release(self) -> None:
        good = self.state["migrations"]
        for ledger in ([{**good[0], "checksum": "00"}, good[1]], [good[0], {**good[1], "success": False}],
                       [*good, {"version": 9, "success": True, "checksum": "00"}]):
            with self.subTest(ledger):
                self.state["migrations"] = ledger
                code, checks, output = self.run_check("before")
                self.assertEqual((code, checks["migrations"]["status"]), (1, "fail"))
                self.assertIn("DO NOT RELEASE", output)

    def test_unreachable_or_unconfigured_database_is_incomplete(self) -> None:
        self.state["down"] = True
        self.assertEqual(self.run_check("before")[0], 2)
        del self.config["psql"]
        self.assertEqual(self.run_check("before")[0], 2)

    def test_a_half_built_index_blocks_the_release_and_is_investigated_after_it(self) -> None:
        self.state["indexes"] = ["idx_half_built"]
        code, checks, _ = self.run_check("before")
        self.assertEqual((code, checks["database indexes"]["status"]), (1, "fail"))
        self.assertIn("idx_half_built", checks["database indexes"]["detail"])
        self.assertEqual(self.release()[0], 3)

    def test_an_expired_revocation_list_empties_the_catalog_too(self) -> None:
        now = datetime.now(timezone.utc)
        self.write_index(now + timedelta(days=300), revocations=now - timedelta(days=1))
        code, checks, _ = self.run_check("before")
        self.assertEqual((code, checks["extension catalog signature"]["status"]), (1, "fail"))
        self.assertIn("revocations.json", checks["extension catalog signature"]["detail"])

    def test_catalog_expiry_warns_and_then_fails(self) -> None:
        now = datetime.now(timezone.utc)
        for days, status, expected in ((10, "warn", 0), (-1, "fail", 1)):
            self.write_index(now + timedelta(days=days))
            code, checks, _ = self.run_check("before")
            self.assertEqual((code, checks["extension catalog signature"]["status"]), (expected, status))

    def test_owner_losing_access_blocks_the_release(self) -> None:
        self.state["owners"] = [self.owner(ACCOUNT, after=False), self.owner(OTHER)]
        code, checks, _ = self.run_check("before", "--owner-account", ACCOUNT)
        self.assertEqual((code, checks["owner access"]["status"]), (1, "fail"))
        # Someone else losing access is what the stricter rule is for: report it only.
        code, checks, _ = self.run_check("before", "--owner-account", OTHER)
        self.assertEqual((code, checks["owner access"]["status"]), (0, "warn"))
        self.assertIn(ACCOUNT, checks["owner access"]["detail"])

    def test_without_a_named_owner_any_loss_or_nobody_left_blocks(self) -> None:
        for owners in ([self.owner(ACCOUNT), self.owner(OTHER, after=False)], []):
            self.state["owners"] = owners
            self.assertEqual(self.run_check("before")[0], 1)

    def test_owners_without_a_passkey_cannot_act_so_the_release_waits(self) -> None:
        self.state["owners"] = [self.owner(ACCOUNT, passkey=False), self.owner(OTHER, after=False)]
        code, checks, _ = self.run_check("before", "--owner-account", ACCOUNT)
        self.assertEqual((code, checks["owner access"]["status"]), (1, "fail"))
        self.assertIn("passkey", checks["owner access"]["detail"])

        self.state["owners"] = [self.owner(ACCOUNT, passkey=False), self.owner(OTHER)]
        code, checks, _ = self.run_check("before", "--owner-account", ACCOUNT)
        self.assertEqual((code, checks["owner access"]["status"]), (0, "warn"))

    def test_after_the_release_and_a_rollback_someone_must_still_be_an_owner(self) -> None:
        _, _, _ = self.run_check("before")
        self.state["owners"] = [self.owner(ACCOUNT, after=False)]
        code, checks, _ = self.release()
        self.assertEqual((code, checks["owner access"]["status"]), (3, "fail"))
        # The restored version still follows the older, wider rule.
        outcome = site_check.judge_owners(self.state["owners"], None, "rollback")
        self.assertEqual(outcome.status, "pass")
        self.assertEqual(site_check.judge_owners([], None, "rollback").status, "fail")

    def test_a_malformed_pin_is_ignored_as_the_server_does(self) -> None:
        for value in (None, "", "short", "!" * 43):
            self.assertIsNone(site_check.pinned_key(value))

    def test_owner_query_uses_the_running_service_settings_and_is_read_only(self) -> None:
        self.state["env"] = {"ROX_OWNER_EMAILS": " O'Neil@Example.com ,bad", "ROX_OWNER_ACCOUNT_ID": ACCOUNT}
        self.run_check("before")
        log = (self.root / "sql.log").read_text()
        self.assertIn("ARRAY['o''neil@example.com']::text[]", log)
        self.assertIn(f"'{ACCOUNT}'::uuid", log)
        self.assertEqual(log.count("BEGIN READ ONLY;"), 3)
        (self.root / "sql.log").unlink()
        self.state["env"] = {}
        self.run_check("before")
        self.assertIn("ARRAY['hi@rox.one']::text[]", (self.root / "sql.log").read_text())


class WritingTests(SiteCheckCase):
    def test_document_and_drive_round_trip_and_clean_up(self) -> None:
        code, checks, output = self.release("--write")
        self.assertEqual((code, checks["document save"]["status"], checks["drive file"]["status"]), (0, "pass", "pass"), output)
        self.assertEqual((self.site.documents, self.site.uploads), ({}, {}))
        self.assertEqual(self.site.download_cookies, [None])

    def test_lost_save_and_changed_file_ask_for_a_rollback_and_still_clean_up(self) -> None:
        for fault, name in (("save", "document save"), ("drive", "drive file")):
            with self.subTest(fault):
                self.site.faults = {fault}
                code, checks, _ = self.release("--write")
                self.assertEqual((code, checks[name]["status"]), (1, "fail"))
                self.assertEqual((self.site.documents, self.site.uploads), ({}, {}))

    def test_a_write_that_failed_before_the_release_too_is_investigated(self) -> None:
        self.site.faults = {"storage-refuses"}
        code, checks, _ = self.run_check("before", "--write")
        self.assertEqual((code, checks["drive file"]["status"]), (3, "fail"))
        self.assertIn("SignatureDoesNotMatch", checks["drive file"]["detail"])
        self.assertEqual((self.site.documents, self.site.uploads), ({}, {}))

        baseline = str(self.report_path)
        code, checks, _ = self.release("--write", "--baseline", baseline)
        self.assertEqual((code, checks["drive file"]["knownBefore"]), (3, True))
        self.site.faults = {"storage-refuses", "save"}
        self.assertEqual(self.release("--write", "--baseline", baseline)[0], 1)

    def test_leftover_test_data_is_named(self) -> None:
        self.site.faults = {"cleanup"}
        code, checks, _ = self.release("--write")
        self.assertEqual(code, 3)
        self.assertIn("doc-1", checks["document cleanup"]["detail"])

    def test_leftover_is_named_when_the_site_stops_answering(self) -> None:
        self.site.faults = {"cleanup-hangup"}
        checks = self.release("--write", "--agent-run")[1]
        self.assertIn("doc-1", checks["document cleanup"]["detail"])
        self.assertIn("file-1", checks["drive cleanup"]["detail"])

    def test_a_malformed_download_address_still_cleans_up_and_reports(self) -> None:
        self.site.faults = {"address"}
        code, checks, _ = self.release("--write")
        self.assertEqual((code, checks["drive file"]["status"], self.site.uploads), (1, "fail", {}))

    def test_agent_run_needs_its_own_flag(self) -> None:
        self.assertNotIn("agent run", self.release("--write")[1])
        code, checks, output = self.release("--agent-run")
        self.assertEqual((code, checks["agent run"]["status"]), (0, "pass"), output)
        self.assertIn("DELETE /agent-harness/agent-sessions/run-1", self.site.writes)

    def test_agent_without_answer_or_quota(self) -> None:
        for fault, name, expected in (("agent", "agent run", (3, "fail")), ("quota", "agent start", (2, "blocked"))):
            self.site.faults = {fault}
            code, checks, _ = self.release("--agent-run")
            self.assertEqual((code, checks[name]["status"]), expected)

    def test_sign_in_code_goes_to_the_signed_in_account_only(self) -> None:
        code, checks, output = self.release("--sign-in-code")
        self.assertEqual((code, checks["sign-in code"]["status"]), (0, "pass"), output)
        self.site.faults = {"sso"}
        self.assertEqual(self.release("--sign-in-code")[1]["sign-in code"]["status"], "blocked")

    def test_a_returned_sign_in_code_is_a_leak_on_a_public_site(self) -> None:
        self.assertIsNone(site_check.sign_in_problem({}, public=True))
        self.assertIsNone(site_check.sign_in_problem({"code": "1"}, public=False))
        self.assertIn("returned", site_check.sign_in_problem({"code": "1"}, public=True))


class InputTests(SiteCheckCase):
    def test_only_https_or_loopback_origins(self) -> None:
        for origin in ("http://app.example.com", "https://user@app.example.com", "https://app.example.com/path", "ftp://localhost"):
            with self.subTest(origin), self.assertRaises(ReleaseError):
                site_check.site_origin(origin)
        self.assertEqual(site_check.site_origin("https://app.example.com/"), "https://app.example.com")

    def test_source_has_to_be_the_released_version(self) -> None:
        with self.assertRaisesRegex(ReleaseError, "not a checkout"):
            site_check.require_checkout(self.source, OLD_SHA)

    def test_unknown_configuration_key_is_refused(self) -> None:
        self.config["psqll"] = ["psql"]
        (self.root / "config.json").write_text(json.dumps(self.config))
        with self.assertRaisesRegex(ReleaseError, "psqll"):
            site_check.load_config(self.root / "config.json")

    def test_mistakes_have_their_own_exit_code(self) -> None:
        error = io.StringIO()
        from contextlib import redirect_stderr
        with redirect_stderr(error):
            self.assertEqual(site_check.main(["release", "--config", "/nonexistent.json"]), 4)
            self.assertEqual(site_check.main(["before", "--config", "/nonexistent.json", "--source", "/", "--report", "/tmp/x"]), 4)


@unittest.skipUnless(os.environ.get("SITE_CHECK_TEST_PSQL"), "SITE_CHECK_TEST_PSQL names a psql command for a scratch database")
class RealDatabaseTests(unittest.TestCase):
    """The SQL against a migrated scratch database; everything runs in a rolled-back transaction."""

    psql = json.loads(os.environ.get("SITE_CHECK_TEST_PSQL", "[]"))

    def test_ledger_matches_this_checkout(self) -> None:
        source = Path(__file__).resolve().parents[3]
        rows = site_check.query(self.psql, site_check.LEDGER_SQL)
        result = site_check.check_migrations(rows, source, "release")
        self.assertEqual(result.status, "pass", result.detail)

    def test_finds_an_unusable_index(self) -> None:
        self.assertEqual(site_check.query(self.psql, site_check.BROKEN_INDEX_SQL), [])
        sql = f"""BEGIN;
            UPDATE pg_index SET indisvalid = false WHERE indexrelid = 'idx_owner_platform_admins_email_lower'::regclass;
            {site_check.BROKEN_INDEX_SQL}
            ROLLBACK;"""
        output = subprocess.run([*self.psql, *site_check.PSQL_FLAGS], text=True, capture_output=True, check=True, input=sql).stdout
        self.assertEqual(json.loads(output), ["idx_owner_platform_admins_email_lower"])

    def test_admission_before_and_after_the_stricter_rule(self) -> None:
        seed = (Path(__file__).parent / "fixtures/site_check_owners.sql").read_text()
        sql = site_check.owner_sql(["configured@example.com", "handled@rox.one"], None)
        output = subprocess.run([*self.psql, *site_check.PSQL_FLAGS], text=True, capture_output=True, check=True,
                                input=f"BEGIN;\n{seed}\n{sql}\nROLLBACK;\n").stdout
        found = json.loads(output.strip().splitlines()[-1])
        # a1 has a live passkey, a2 only a revoked one, b1 none.
        self.assertEqual({row["account"][-2:] for row in found if row["passkey"]}, {"a1"})
        rows = {row["account"][-2:]: (row["now"], row["after"]) for row in found}
        self.assertEqual({key: value for key, value in rows.items() if key[0] in "ab"}, {
            "a1": (True, True),    # configured address
            "a2": (True, True),    # handle whose address is configured
            "a3": (True, True),    # grant linked to the account
            "a4": (True, True),    # unlinked grant to a login address
            "a5": (True, False),   # unlinked grant to a handle address
            "a6": (True, False),   # grant to the login address, linked to another account
        })

    def test_the_configured_owner_needs_the_pinned_passkey(self) -> None:
        seed = (Path(__file__).parent / "fixtures/site_check_owners.sql").read_text()
        owner = uuid.UUID("00000000-0000-4000-8000-0000000000a1")
        for key, accepted in ((b"x", True), (b"another key", False)):
            with self.subTest(accepted=accepted):
                pin = site_check.pinned_key(base64.urlsafe_b64encode(hashlib.sha256(key).digest()).decode().rstrip("="))
                sql = site_check.owner_sql([], owner, pin)
                output = subprocess.run([*self.psql, *site_check.PSQL_FLAGS], text=True, capture_output=True, check=True,
                                        input=f"BEGIN;\n{seed}\n{sql}\nROLLBACK;\n").stdout
                rows = {row["account"]: row["passkey"] for row in json.loads(output.strip().splitlines()[-1])}
                self.assertEqual(rows[str(owner)], accepted)


if __name__ == "__main__":
    unittest.main()
