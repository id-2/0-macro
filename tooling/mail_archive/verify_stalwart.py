"""Verify the transfer against a fresh local Stalwart 1.3.0 binary.

Run beside archive.py, transfer.py and jmap_client.py. Supply a separately
verified binary with --binary. The fixture uses a temporary RocksDB, synthetic
mail and credentials, and one HTTP listener on an ephemeral loopback port.
It never configures SMTP, IMAP, public DNS or a real mail account.
"""

import argparse
import base64
import errno
import hashlib
import json
import os
import re
import secrets
import socket
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request
from contextlib import contextmanager
from email import policy
from email.parser import BytesParser
from pathlib import Path
from tempfile import TemporaryDirectory

import archive
import transfer
from jmap_client import CORE, Client, NoRedirect, TransferError

ADMIN = "urn:stalwart:jmap"


def require(condition, code):
    """Keep every verification check active when Python optimization is enabled."""
    if not condition:
        raise RuntimeError(code)


class PortInUse(RuntimeError):
    """A startup log confirmed another listener owns this fixture's port."""


class Fixture:
    """Small explicit bootstrap for the tested Stalwart 1.3.0 schema."""

    def __init__(self, binary, root):
        self.binary, self.root = binary, root
        self.password = secrets.token_urlsafe(32)
        self.admin_password = secrets.token_urlsafe(32)
        self.credentials = root / "credentials.json"
        transfer.write_private(self.credentials, {
            "username": "fixture@example.invalid", "password": self.password,
        })
        self.other_password = secrets.token_urlsafe(32)
        self.other_credentials = root / "other-credentials.json"
        transfer.write_private(self.other_credentials, {
            "username": "other@example.invalid", "password": self.other_password,
        })
        transfer.write_private(root / "config.json", {
            "@type": "RocksDb", "path": str(root / "data"),
        })
        (root / "tmp").mkdir(mode=0o700)
        self.opener = urllib.request.build_opener(
            urllib.request.ProxyHandler({}), NoRedirect(),
        )
        self.port_reservation = socket.socket()
        try:
            self.port_reservation.bind(("127.0.0.1", 0))
            self.port = self.port_reservation.getsockname()[1]
        except BaseException:
            self.port_reservation.close()
            raise
        self.base = f"http://127.0.0.1:{self.port}"

    def close(self):
        if self.port_reservation is not None:
            self.port_reservation.close()
            self.port_reservation = None

    def check_port_conflict(self, offset):
        # Only this process start's diagnostics can identify a bind conflict.
        with (self.root / "server.log").open("rb") as stream:
            stream.seek(offset)
            text = stream.read().decode("utf-8", errors="replace")
        text = re.sub(r"\x1b\[[0-9;]*m", "", text)
        for line in text.splitlines():
            address = (
                re.search(r"\blocalIp\s*=\s*127\.0\.0\.1\b", line)
                and re.search(rf"\blocalPort\s*=\s*{self.port}\b", line)
            )
            bind_failure = (
                address and "(network.listen-error)" in line
            ) or f"Failed to bind to 127.0.0.1:{self.port}:" in line
            if bind_failure and (
                "address already in use" in line.lower()
                or f"os error {errno.EADDRINUSE})" in line
            ):
                raise PortInUse("fixture_port_in_use")

    def request(self, path, body=None, admin=False):
        username = "fixture-admin" if admin else "fixture@example.invalid"
        password = self.admin_password if admin else self.password
        token = base64.b64encode(f"{username}:{password}".encode()).decode()
        url = self.base + path
        for attempt in range(4):
            req = urllib.request.Request(
                url, data=None if body is None else json.dumps(body).encode(),
                headers={"Authorization": "Basic " + token, "Content-Type": "application/json"},
            )
            try:
                with self.opener.open(req, timeout=10) as response:
                    return json.load(response)
            except urllib.error.HTTPError as exc:
                if path != "/.well-known/jmap" or body is not None or exc.code not in (301, 302, 303, 307, 308):
                    raise
                next_url = urllib.parse.urljoin(url, exc.headers.get("Location", ""))
                if attempt == 3 or next_url == url or not next_url.startswith(self.base + "/"):
                    raise RuntimeError("fixture_redirect_rejected") from None
                url = next_url

    def admin(self, name, args):
        response = self.request("/jmap/", {
            "using": [CORE, ADMIN], "methodCalls": [[name, args, "fixture"]],
        }, admin=True)["methodResponses"][0]
        if response[0] != name:
            raise RuntimeError("fixture_management_failed")
        return response[1]

    def create(self, kind, value):
        response = self.admin("x:" + kind + "/set", {"create": {"fixture": value}})
        if response.get("notCreated"):
            raise RuntimeError("fixture_creation_failed_" + kind)
        return response["created"]["fixture"]["id"]

    @contextmanager
    def server(self, recovery=False):
        env = {key: value for key, value in os.environ.items()
               if not key.startswith("STALWART_") and key != "CONFIG_PATH"}
        env.update(
            STALWART_RECOVERY_MODE_BIND="127.0.0.1",
            STALWART_RECOVERY_MODE_PORT=str(self.port),
            STALWART_PUBLIC_URL=self.base,
            STALWART_HOSTNAME="mail.example.invalid",
            TOKIO_WORKER_THREADS="2",
            TMPDIR=str(self.root / "tmp"),
        )
        if recovery:
            env["STALWART_RECOVERY_MODE"] = "1"
            env["STALWART_RECOVERY_ADMIN"] = "fixture-admin:" + self.admin_password
        with (self.root / "server.log").open("ab") as log:
            offset = log.tell()
            # The reservation narrows the unavoidable bind/exec handoff race.
            # A confirmed conflict restarts the entire fixture with a new store.
            self.close()
            process = subprocess.Popen(
                [str(self.binary), "--config", str(self.root / "config.json")],
                cwd=self.root, env=env, stdout=log, stderr=log,
            )
            try:
                # Fresh RocksDB setup and the server's first web-application
                # download precede listener readiness. Warm restarts are faster.
                started = time.monotonic()
                deadline = started + 180
                last_notice = 0
                while time.monotonic() < deadline:
                    self.check_port_conflict(offset)
                    if process.poll() is not None:
                        raise RuntimeError("fixture_server_exited")
                    try:
                        self.request("/.well-known/jmap", admin=recovery)
                        break
                    except (OSError, ValueError):
                        pass
                    elapsed = int(time.monotonic() - started)
                    if elapsed >= last_notice + 30:
                        print(json.dumps({"phase": "fixture_startup", "recovery": recovery, "elapsed_seconds": elapsed}), flush=True)
                        last_notice = elapsed
                    time.sleep(0.1)
                else:
                    raise RuntimeError("fixture_startup_timeout")
                yield
            finally:
                process.terminate()
                try:
                    process.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()

    def provision(self):
        with self.server(recovery=True):
            domain = self.create("Domain", {
                "name": "example.invalid",
                "certificateManagement": {"@type": "Manual"},
                "dkimManagement": {"@type": "Manual"},
                "dnsManagement": {"@type": "Manual"},
            })
            self.account = self.create("Account", {
                "@type": "User", "name": "fixture", "domainId": domain,
                "credentials": {"0": {"@type": "Password", "secret": self.password}},
                "roles": {"@type": "User"},
            })
            self.other_account = self.create("Account", {
                "@type": "User", "name": "other", "domainId": domain,
                "credentials": {"0": {"@type": "Password", "secret": self.other_password}},
                "roles": {"@type": "User"},
            })
            self.create("NetworkListener", {
                "name": "fixture-http", "bind": {f"127.0.0.1:{self.port}": True},
                "protocol": "http", "useTls": False, "implicitTls": False,
            })
            configured = self.admin("x:SystemSettings/set", {"update": {"singleton": {
                "defaultHostname": "mail.example.invalid", "defaultDomainId": domain,
            }}})
            if configured.get("notUpdated"):
                raise RuntimeError("fixture_settings_failed")
            listeners = self.admin("x:NetworkListener/get", {"ids": None})["list"]
            require(len(listeners) == 1, "fixture_listener_count_mismatch")
            require(listeners[0]["bind"] == {f"127.0.0.1:{self.port}": True}, "fixture_listener_address_mismatch")
            require(listeners[0]["protocol"] == "http", "fixture_listener_protocol_mismatch")

    def client(self):
        return Client(
            self.base + "/.well-known/jmap", self.credentials,
            self.account, allow_loopback_http=True,
        )


def report(check, **details):
    print(json.dumps({"check": check, "passed": True, **details}), flush=True)


def exercise(fixture):
    root = fixture.root
    source = root / "source"
    source.mkdir()
    attachment = bytes(range(256)) * 8193  # 2 MiB + 256 bytes.
    header = (
        b"From: source@example.invalid\r\nTo: fixture@example.invalid\r\n"
        b"Date: Mon, 1 Jan 2001 03:00:00 +0300\r\n"
        b"Message-ID: <same-id@example.invalid>\r\n"
    )
    large = header + (
        b"Subject: Synthetic attachment\r\nMIME-Version: 1.0\r\n"
        b"Content-Type: multipart/mixed; boundary=proof\r\n\r\n"
        b"--proof\r\nContent-Type: text/plain\r\n\r\nSynthetic body\r\n"
        b"--proof\r\nContent-Type: application/octet-stream\r\n"
        b"Content-Disposition: attachment; filename=proof.bin\r\n"
        b"Content-Transfer-Encoding: base64\r\n\r\n"
    ) + base64.encodebytes(attachment).replace(b"\n", b"\r\n") + b"\r\n--proof--\r\n"
    small = header + b"Subject: Different bytes\r\n\r\nDifferent body\r\n"
    for i, raw in enumerate((large, small, small)):
        (source / f"{i}.eml").write_bytes(raw)
    db, journal, plan_file = root / "archive.db", root / "journal.db", root / "plan.json"
    imported = archive.ingest(source, db, "live-fixture")
    require(imported["ok"] and imported["new"] == 3, "source_ingest_failed")
    source.rename(root / "offline-source")
    mapping = {row["key"]: {
        "sha256": row["sha256"], "size": row["size"],
        "mailboxes": ["Alpha/Sub", "Beta"] if i == 0 else ["Beta"],
        "keywords": {"$seen": True, "$flagged": True, "source-tag": True},
        "receivedAt": "2001-01-01T03:00:00+03:00",
    } for i, row in enumerate(transfer.inventory(db))}
    mapping_file = root / "mapping.json"
    transfer.write_private(mapping_file, {
        "version": 1, "complete": True, "source_errors": [], "entries": mapping,
    })
    with fixture.server():
        client = fixture.client()
        transfer.make_plan(db, client, plan_file, mapping_file)
        plan = transfer.read_plan(plan_file)
        require(all(row["receivedAt"] == "2001-01-01T00:00:00Z" for row in plan["entries"]), "plan_date_mismatch")
        report("source_and_plan", occurrences=3, unique_mime=2, attachment_bytes=len(attachment), source_offline=True)
        original_call = client.call
        original_upload = client.upload
        lost = False

        def pause_before_next_upload(raw):
            if lost:
                raise KeyboardInterrupt
            return original_upload(raw)

        def lose_import_reply(name, args):
            nonlocal lost
            response = original_call(name, args)
            if name == "Email/import" and not lost:
                lost = True
                marker = next(k for k in args["emails"]["mail"]["keywords"] if k.startswith("rox-import-"))
                ids = original_call("Email/query", {"filter": {"hasKeyword": marker}, "limit": 2})["ids"]
                require(len(ids) == 1, "marker_not_immediately_searchable")
                report("marker_immediately_searchable")
                raise TransferError("simulated_lost_reply")
            return response

        client.call = lose_import_reply
        client.upload = pause_before_next_upload
        try:
            transfer.execute(db, plan, client, journal)
        except KeyboardInterrupt:
            require(lost, "paused_before_import")
        else:
            raise RuntimeError("fixture_did_not_pause")
        committed = client.lookup(plan["entries"][0]["marker"])
        require(committed is not None, "paused_import_missing")
        require(original_call("Email/query", {"limit": 4})["ids"] == [committed], "paused_import_wrote_other_items")
        report("lost_reply_after_actual_import")
        report("paused_after_one_durable_message")

    with fixture.server():
        client = fixture.client()
        resumed = transfer.execute(db, plan, client, journal)
        require(resumed["ok"] and resumed["counts"] == {"verified_existing": 1, "verified_new": 2}, "resume_not_idempotent")
        ids = [client.lookup(row["marker"]) for row in plan["entries"]]
        require(None not in ids and len(set(ids)) == 3, "remote_occurrence_count_mismatch")
        report("resume_without_duplicates", distinct_remote_occurrences=len(set(ids)))
        require(ids[0] == committed, "paused_import_replaced")
        other = Client(
            fixture.base + "/.well-known/jmap", fixture.other_credentials,
            fixture.other_account, allow_loopback_http=True,
        )
        require(fixture.account not in other.session["accounts"], "owner_account_exposed")
        try:
            other.call("Email/get", {"accountId": fixture.account, "ids": [committed]})
        except TransferError as exc:
            require(str(exc) == "method_accountNotFound", "foreign_account_wrong_error")
        else:
            raise RuntimeError("foreign_account_read_allowed")
        report("foreign_account_cannot_read_owner_message")
        bad_blob = client.upload(b"synthetic invalid EML without headers\r\n")
        rejected = client.call("Email/import", {"emails": {
            "invalid": {"blobId": bad_blob, "mailboxIds": {}},
        }})
        require(not rejected.get("created") and rejected.get("notCreated", {}).get("invalid"), "invalid_import_not_rejected")
        require(set(client.call("Email/query", {"limit": 4})["ids"]) == set(ids), "invalid_import_changed_mailbox")
        report("invalid_import_record_rejected_without_delivery")
        for row, email_id in zip(plan["entries"], ids):
            downloaded = client.download(client.get_email(email_id)["blobId"])
            require(len(downloaded) == row["size"] and hashlib.sha256(downloaded).hexdigest() == row["sha256"], "download_content_mismatch")
            if row["size"] == len(large):
                parsed = BytesParser(policy=policy.default).parsebytes(downloaded)
                parts = list(parsed.iter_attachments())
                require(len(parts) == 1 and parts[0].get_payload(decode=True) == attachment, "decoded_attachment_mismatch")
        require(transfer.execute(db, plan, client, journal, verify_only=True)["ok"], "initial_verification_failed")
        report("raw_bytes_attachment_folders_flags_and_date_verified")
        changed = client.call("Email/set", {"update": {ids[0]: {"keywords/fixture-change": True}}})
        require(not changed.get("notUpdated"), "remote_metadata_edit_failed")
        negative = transfer.execute(db, plan, client, journal, verify_only=True)
        require(not negative["ok"] and negative["counts"].get("metadata_mismatch") == 1, "remote_metadata_change_not_detected")
        restored = client.call("Email/set", {"update": {ids[0]: {"keywords/fixture-change": None}}})
        require(not restored.get("notUpdated"), "remote_metadata_restore_failed")
        report("remote_metadata_change_detected")
    # The same store and journal survive an actual process stop/start.
    with fixture.server():
        client = fixture.client()
        resumed = transfer.execute(db, plan, client, journal)
        require(resumed["ok"] and resumed["counts"] == {"verified_existing": 3}, "restart_resume_failed")
        require(transfer.execute(db, plan, client, journal, verify_only=True)["ok"], "restart_verification_failed")
        ids = [client.lookup(row["marker"]) for row in plan["entries"]]
        require(len(set(ids)) == 3 and None not in ids, "restart_occurrence_count_mismatch")
        report("restart_and_repeat_without_duplicates")
        removed = client.call("Email/set", {"destroy": [ids[0]]})
        require(not removed.get("notDestroyed"), "remote_delete_failed")
        negative = transfer.execute(db, plan, client, journal)
        require(not negative["ok"] and negative["counts"].get("email_missing") == 1, "remote_deletion_not_detected")
        require(client.lookup(plan["entries"][0]["marker"]) is None, "deleted_message_recreated")
        report("deleted_message_not_silently_recreated")


def verify(binary, version):
    for attempt in range(1, 4):
        try:
            with TemporaryDirectory(prefix="rox-stalwart-proof-") as temporary:
                fixture = Fixture(binary, Path(temporary))
                try:
                    fixture.provision()
                    report("fresh_loopback_only_fixture", version=version)
                    exercise(fixture)
                finally:
                    fixture.close()
            print(json.dumps({"ok": True, "server_version": version, "temporary_fixture_removed": True, "attempts": attempt}), flush=True)
            return
        except PortInUse:
            if attempt == 3:
                raise
            print(json.dumps({"phase": "fixture_retry", "reason": "port_in_use", "attempt": attempt}), flush=True)


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    version = subprocess.run([str(binary), "--version"], check=True, capture_output=True, text=True, timeout=10).stdout.strip()
    if version != "1.3.0":
        raise RuntimeError("fixture_requires_stalwart_1_3_0")
    verify(binary, version)


if __name__ == "__main__":
    main()
