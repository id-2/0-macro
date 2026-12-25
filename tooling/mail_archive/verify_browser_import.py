"""Run the browser's EML import against the real email service.

Starts one `email_service` binary with its own database, Redis and an
S3/SQS server (moto), serves the built settings fixture on the same origin,
and runs `verify_browser_import.mjs` in Chromium. Only the other Macro services
are stand-ins: they answer `{}`. Mail, names and credentials are synthetic,
every listener is on loopback, and everything started here is removed at the
end. See "Reproduce the connected browser verification" in README.md.
"""

import argparse
import base64
import hashlib
import hmac
import http.client
import http.server
import json
import mimetypes
import os
import re
import shutil
import socket
import subprocess
import tempfile
import threading
import time
import urllib.parse
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SESSION = "mail-import-proof"
BUCKET = "email-attachments"
OWNER, STRANGER = "owner@example.test", "stranger@example.test"
FIXTURE_FILES = {
    "ROX_API_TOKEN_PUBLIC_KEY": "tooling/xtask/crates/xtask_local/src/local/identity/macro-api-token.local.public.pem",
    "EMAIL_SERVICE_CLOUDFRONT_SIGNER_PRIVATE_KEY": "crates/comms/call/outbound/src/s3_recording_storage/test_private_key.pem",
}


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def wait_for(check, what, seconds=60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            if check():
                return
        except OSError:
            pass
        time.sleep(0.1)
    raise RuntimeError(f"{what} did not start")


def session_token(email, fusion_id):
    """A personal session, signed with this stand's own secret."""

    def encode(value):
        raw = value if type(value) is bytes else json.dumps(value).encode()
        return base64.urlsafe_b64encode(raw).rstrip(b"=")

    body = (
        encode({"alg": "HS256", "typ": "JWT", "kid": "fromFusionauth"})
        + b"."
        + encode(
            {
                "aud": SESSION,
                "iss": SESSION,
                "tid": SESSION,
                "exp": int(time.time()) + 7200,
                "email": email,
                "fusion_user_id": fusion_id,
                "rox_user_id": f"macro|{email}",
                "rox_organization_id": None,
                "root_rox_id": None,
            }
        )
    )
    return (
        body + b"." + encode(hmac.new(SESSION.encode(), body, hashlib.sha256).digest())
    ).decode()


class Stand:
    def __init__(self, args, root):
        self.args, self.root, self.processes = args, root, []
        self.aws = f"http://127.0.0.1:{free_port()}"
        self.redis, self.service = free_port(), free_port()
        self.database = "mail_import_proof_" + uuid.uuid4().hex[:12]
        parts = urllib.parse.urlsplit(args.database_url)
        self.database_url = urllib.parse.urlunsplit(
            parts._replace(path="/" + self.database)
        )
        self.template = parts.path.lstrip("/")
        self.admin_url = urllib.parse.urlunsplit(parts._replace(path="/postgres"))
        # What the browser side may ask the proxy to do or read.
        self.lock = threading.Lock()
        self.traffic = {"requests": 0, "sent": 0, "received": 0}
        self.lose_reply = False

    def spawn(self, name, command, env=None):
        log = (self.root / f"{name}.log").open("wb")
        process = subprocess.Popen(
            command, env=env, stdout=log, stderr=log, cwd=self.root
        )
        self.processes.append(process)
        return process

    def psql(self, statement, url=None):
        return subprocess.run(
            [
                "psql",
                url or self.database_url,
                "-XAtq",
                "-v",
                "ON_ERROR_STOP=1",
                "-c",
                statement,
            ],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    def start(self):
        self.psql(
            f'CREATE DATABASE "{self.database}" TEMPLATE "{self.template}"',
            self.admin_url,
        )
        self.spawn(
            "redis",
            [
                "redis-server",
                "--port",
                str(self.redis),
                "--bind",
                "127.0.0.1",
                "--save",
                "",
            ],
        )
        port = self.aws.rsplit(":", 1)[1]
        self.spawn("aws", [self.args.moto, "-H", "127.0.0.1", "-p", port])
        for target in (self.redis, int(port)):
            wait_for(
                lambda: socket.create_connection(("127.0.0.1", target), 1).close()
                is None,
                "a local server",
            )
        self.request_aws("PUT", f"/{BUCKET}")
        others = self.serve(OtherServices)
        env = {
            "PATH": os.environ["PATH"],
            "RUST_MIN_STACK": "67108864",
            "RUST_LOG": "warn,librdkafka=off,rdkafka=off",
            "NO_COLOR": "1",
            "ENVIRONMENT": "local",
            "PORT": str(self.service),
            "ROX_DB_URL": self.database_url,
            "REDIS_URI": f"redis://127.0.0.1:{self.redis}",
            "KAFKA_BROKERS": "127.0.0.1:9",
            "LOCAL_AWS_URL": self.aws,
            "ATTACHMENT_BUCKET": BUCKET,
            "EMAIL_SERVICE_CLOUDFRONT_DISTRIBUTION_URL": f"{self.aws}/{BUCKET}",
            "EMAIL_SERVICE_CLOUDFRONT_SIGNER_PUBLIC_KEY_ID": SESSION,
            "GMAIL_GCP_QUEUE": "projects/local/topics/gmail",
            "AUTHENTICATION_SERVICE_SECRET_KEY": SESSION,
            "INTERNAL_API_KEY": SESSION,
            "IMAP_CREDENTIAL_KMS_KEY_ID": "alias/local",
            "DEADSIMPLE_API_KEY": SESSION,
            "DEADSIMPLE_WEBHOOK_SECRET": SESSION,
            "AUDIENCE": SESSION,
            "ISSUER": SESSION,
            "JWT_SECRET_KEY": SESSION,
            "ROX_API_TOKEN_ISSUER": SESSION,
            "NOTIFICATIONS_ENABLED": "false",
            "OUTLOOK_CONNECTIONS_ENABLED": "false",
            "OUTLOOK_SYNC_ENABLED": "false",
            "OUTLOOK_WRITES_ENABLED": "false",
            "SENT_UNDO_DELAY_SECS": "1",
        }
        for name, path in FIXTURE_FILES.items():
            env[name] = (ROOT / path).read_text()
        # Nothing here may reach a provider or another Macro service.
        for name in (
            "DEAD_SIMPLE_API",
            "GMAIL_API",
            "GOOGLE_PEOPLE_API",
            "GOOGLE_CALENDAR_API",
            "GOOGLE_OAUTH_CERTS",
            "GOOGLE_OAUTH_TOKEN_INFO",
            "MICROSOFT_GRAPH",
            "MICROSOFT_LOGIN",
            "AUTH_SERVICE",
            "STATIC_FILE_SERVICE",
            "DOCUMENT_STORAGE_SERVICE",
            "CONNECTION_GATEWAY",
        ):
            env[f"OVERRIDE_{name}_URL"] = f"{others}/{name.lower()}"
        queues = (ROOT / "crates/testing/email_e2e/src/infra/sqs.rs").read_text()
        for name in re.findall(r'override_env: "(\w+)"', queues):
            self.request_aws(
                "POST",
                "/",
                urllib.parse.urlencode({"Action": "CreateQueue", "QueueName": name}),
            )
            env[name] = f"{self.aws}/123456789012/{name}"
        process = self.spawn("email_service", [str(self.args.service.resolve())], env)

        def healthy():
            if process.poll() is not None:
                raise RuntimeError(
                    "email_service exited: "
                    + (self.root / "email_service.log").read_text()[-3000:]
                )
            return self.call(self.service, "GET", "/health")[0] == 200

        wait_for(healthy, "email_service")
        self.origin = self.serve(Origin)

    def request_aws(self, method, path, body=None):
        headers = {
            "Authorization": "AWS4-HMAC-SHA256 Credential=test/20260101/us-east-1/sqs/aws4_request"
        }
        if body:
            headers["Content-Type"] = "application/x-www-form-urlencoded"
        else:
            headers["Authorization"] = headers["Authorization"].replace("sqs", "s3")
        status, answer = self.call(
            int(self.aws.rsplit(":", 1)[1]), method, path, body, headers
        )[::2]
        if status >= 300:
            raise RuntimeError(
                f"the AWS stand-in refused {path}: {status} {answer[:300]}"
            )
        return answer

    @staticmethod
    def call(port, method, path, body=None, headers=None):
        connection = http.client.HTTPConnection("127.0.0.1", port, timeout=150)
        try:
            connection.request(method, path, body, headers or {})
            response = connection.getresponse()
            return response.status, response.getheaders(), response.read()
        finally:
            connection.close()

    def serve(self, handler):
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
        server.stand = self
        threading.Thread(target=server.serve_forever, daemon=True).start()
        return f"http://127.0.0.1:{server.server_address[1]}"

    def user(self, email):
        fusion = str(uuid.uuid4())
        self.psql(
            f"""
            INSERT INTO rox_user (id, username, email, stripe_customer_id)
                VALUES ('{fusion}', '{email}', '{email}', 'cus_{fusion}');
            INSERT INTO "User" (id, email, rox_user_id) VALUES ('macro|{email}', '{email}', '{fusion}')"""
        )
        link = str(uuid.uuid4())
        self.psql(
            f"""
            INSERT INTO email_links (id, rox_id, fusionauth_user_id, email_address, provider, is_sync_active, is_primary)
                VALUES ('{link}', 'macro|{email}', '{fusion}', '{email}', 'ROX', false, true)"""
        )
        return {"inbox": link, "token": session_token(email, fusion)}

    def stop(self):
        for process in reversed(self.processes):
            process.terminate()
        for process in self.processes:
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
        self.psql(
            f'DROP DATABASE IF EXISTS "{self.database}" WITH (FORCE)', self.admin_url
        )


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def body(self):
        return self.rfile.read(int(self.headers.get("Content-Length") or 0))

    def answer(self, status, body, content_type="application/json", encoding=None):
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        if encoding:
            self.send_header("Content-Encoding", encoding)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def handle_any(self):
        raise NotImplementedError

    def do_GET(self):
        self.handle_any()

    do_POST = do_PUT = do_DELETE = do_PATCH = do_GET


class OtherServices(Handler):
    def handle_any(self):
        self.body()
        self.answer(200, b"{}")


class Origin(Handler):
    """The browser's one origin: the built page, and the service under /email."""

    def handle_any(self):
        stand, path = self.server.stand, urllib.parse.urlsplit(self.path).path
        body = self.body()
        if path == "/proof":
            return self.answer(200, json.dumps(self.proof(json.loads(body))).encode())
        if path.startswith("/email/"):
            return self.forward(body)
        file = (stand.args.page / path.lstrip("/")).resolve()
        if stand.args.page.resolve() not in file.parents or not file.is_file():
            return self.answer(404, b"{}")
        self.answer(
            200,
            file.read_bytes(),
            mimetypes.guess_type(file.name)[0] or "application/octet-stream",
        )

    def forward(self, body):
        stand = self.server.stand
        headers = {
            k: v
            for k, v in self.headers.items()
            if k.lower() not in ("host", "connection", "content-length")
        }
        status, answered, payload = stand.call(
            stand.service, self.command, self.path, body or None, headers
        )
        with stand.lock:
            stand.traffic["requests"] += 1
            stand.traffic["sent"] += len(body)
            stand.traffic["received"] += len(payload)
            lost = stand.lose_reply and self.command == "PUT"
            if lost:
                stand.lose_reply = False
        if lost:
            # The service has answered; the browser never hears it.
            self.close_connection = True
            self.connection.shutdown(socket.SHUT_RDWR)
            return
        answered = {k.lower(): v for k, v in answered}
        self.answer(
            status,
            payload,
            answered.get("content-type", "application/json"),
            answered.get("content-encoding"),
        )

    def proof(self, ask):
        """Direct reads and faults for the browser script, never for the app."""
        stand = self.server.stand
        if "lose_reply" in ask:
            stand.lose_reply = True
        if "delete_message" in ask:
            # The same row deletion every permanent delete ends in.
            stand.psql(
                f"DELETE FROM email_messages WHERE id = '{uuid.UUID(ask['delete_message'])}'"
            )
        if "star_message" in ask:
            stand.psql(f"UPDATE email_messages SET is_starred = true WHERE id = '{uuid.UUID(ask['star_message'])}'")
        if "reset" in ask:
            with stand.lock:
                stand.traffic.update(requests=0, sent=0, received=0)
            if stand.args.statements:
                stand.psql("SELECT pg_stat_statements_reset()")
        if "object" in ask:
            data = stand.request_aws(
                "GET", f"/{BUCKET}/" + urllib.parse.quote(ask["object"])
            )
            return {"size": len(data), "sha256": hashlib.sha256(data).hexdigest()}
        if "message" in ask:
            message = uuid.UUID(ask["message"])
            return json.loads(stand.psql(f"""
                SELECT json_build_object(
                    'source', (SELECT json_build_object('key', object_key, 'sha256', sha256, 'size', size_bytes)
                        FROM email_message_source_blobs WHERE message_id = '{message}'),
                    'attachments', (SELECT json_agg(json_build_object('key', b.object_key, 'name', a.filename) ORDER BY a.filename)
                        FROM email_attachments a JOIN email_attachment_blobs b ON b.attachment_id = a.id
                        WHERE a.message_id = '{message}'))"""))
        result = {
            "traffic": dict(stand.traffic),
            "messages": int(stand.psql("SELECT count(*) FROM email_messages")),
        }
        if stand.args.statements:
            result["database"] = json.loads(
                stand.psql(
                    """
                SELECT json_build_object('statements', coalesce(sum(calls), 0), 'rows', coalesce(sum(rows), 0),
                    'ms', round(coalesce(sum(total_exec_time), 0)::numeric, 1),
                    'buffers', coalesce(sum(shared_blks_hit + shared_blks_read), 0))
                FROM pg_stat_statements s JOIN pg_database d ON d.oid = s.dbid
                WHERE d.datname = current_database() AND query NOT ILIKE '%pg_stat_statements%'"""
                )
            )
        return result


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--service", required=True, type=Path, help="the email_service binary"
    )
    parser.add_argument(
        "--page", required=True, type=Path, help="the built functional fixture"
    )
    parser.add_argument(
        "--database-url",
        required=True,
        help="a local, fully migrated database, used as a template",
    )
    parser.add_argument(
        "--moto", default=shutil.which("moto_server"), help="the moto_server command"
    )
    parser.add_argument(
        "--sizes", default="10,100,1000", help="message counts to measure"
    )
    args = parser.parse_args()
    if urllib.parse.urlsplit(args.database_url).hostname not in (
        "127.0.0.1",
        "localhost",
        "::1",
    ):
        raise SystemExit("the template database must be local")
    if not args.moto:
        raise SystemExit("moto_server is required: pip install 'moto[s3,sqs,server]'")
    with tempfile.TemporaryDirectory(prefix="rox-mail-import-proof-") as temporary:
        stand = Stand(args, Path(temporary))
        args.statements = "pg_stat_statements" in stand.psql(
            "SHOW shared_preload_libraries", stand.admin_url
        )
        try:
            stand.start()
            if args.statements:
                stand.psql("CREATE EXTENSION IF NOT EXISTS pg_stat_statements")
            env = {
                **os.environ,
                "PROOF": json.dumps(
                    {
                        "origin": stand.origin,
                        "sizes": [int(n) for n in args.sizes.split(",") if n],
                        "owner": stand.user(OWNER),
                        "stranger": stand.user(STRANGER),
                        "internalKey": SESSION,
                        "work": temporary,
                    }
                ),
            }
            code = subprocess.run(
                ["node", str(Path(__file__).with_suffix(".mjs"))], env=env
            ).returncode
            if code:
                print((stand.root / "email_service.log").read_text()[-3000:])
                raise SystemExit(code)
        finally:
            stand.stop()


if __name__ == "__main__":
    main()
