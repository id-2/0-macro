"""Deliver a verified local archive to the owner's normal mail view."""

import argparse
import datetime as dt
import json
import os
import re
import sqlite3
import sys
import time
import urllib.parse
import uuid
from contextlib import closing

import archive
from jmap_client import (
    CREDENTIAL_LIMIT,
    HttpTransport,
    TransferError,
    origin,
    private_json,
)
from transfer import inventory, json_bytes, metadata, source_rows, utc, write_private

MANIFEST_LIMIT = 2 * 1024 * 1024


def job_uuid():
    """Encode RFC 9562 UUIDv7 using standard-library random UUID bits."""
    milliseconds = time.time_ns() // 1_000_000
    if not 0 <= milliseconds < 1 << 48:
        raise TransferError("clock_out_of_range")
    random = uuid.uuid4().int
    return str(
        uuid.UUID(
            int=(milliseconds << 80)
            | (7 << 76)
            | (((random >> 64) & 0xFFF) << 64)
            | (2 << 62)
            | (random & ((1 << 62) - 1))
        )
    )


def identifier(value, *, version=None):
    try:
        parsed = uuid.UUID(value)
    except (ValueError, TypeError, AttributeError):
        raise TransferError("invalid_identifier") from None
    if (
        not parsed.int
        or str(parsed) != value
        or (version and parsed.version != version)
    ):
        raise TransferError("invalid_identifier")
    return value


def endpoint(value):
    origin(value)
    parts = urllib.parse.urlsplit(value)
    if parts.query or any(ord(c) < 33 or ord(c) == 127 for c in value):
        raise TransferError("invalid_url")
    return value.rstrip("/")


def manifest_from_rows(rows, target, job_id, fallback):
    if not isinstance(rows, list):
        raise TransferError("invalid_plan")
    if not rows or len(rows) > 1000:
        raise TransferError("import_batch_limit")
    for row in rows:
        if not isinstance(row, dict):
            raise TransferError("invalid_plan")
        for field in ("key", "sha256", "metadata_sha256"):
            if not isinstance(row.get(field), str) or not re.fullmatch(
                "[0-9a-f]{64}", row[field]
            ):
                raise TransferError("invalid_plan")
        if "catalogue_sha256" in row and (
            not isinstance(row["catalogue_sha256"], str)
            or not re.fullmatch("[0-9a-f]{64}", row["catalogue_sha256"])
        ):
            raise TransferError("invalid_plan")
        if (
            type(row.get("size")) is not int
            or not isinstance(row.get("receivedAt"), str)
            or not isinstance(row.get("keywords"), dict)
            or not isinstance(row.get("mailboxes"), list)
            or row.get("date_source")
            not in ("message_date", "explicit_fallback", "source_metadata")
        ):
            raise TransferError("invalid_plan")
        if "source_metadata" in row:
            source_metadata = row["source_metadata"]
            if not isinstance(source_metadata, dict) or set(source_metadata) - {
                "source_ref",
                "source_flags",
            }:
                raise TransferError("invalid_plan")
            if "source_ref" in source_metadata and not isinstance(
                source_metadata["source_ref"], str
            ):
                raise TransferError("invalid_plan")
            if "source_flags" in source_metadata and (
                not isinstance(source_metadata["source_flags"], list)
                or any(
                    not isinstance(flag, str)
                    for flag in source_metadata["source_flags"]
                )
            ):
                raise TransferError("invalid_plan")
        # Reuse source metadata rules before reading fields or contacting a target.
        try:
            canonical = metadata(b"", row, None, "Archive")
        except (TransferError, UnicodeError):
            raise TransferError("invalid_plan") from None
        if any(
            canonical[field] != row[field]
            for field in ("mailboxes", "keywords", "receivedAt")
        ):
            raise TransferError("invalid_plan")
    entries = [
        {
            "key": row["key"],
            "filename": row["key"] + ".eml",
            "sha256": row["sha256"],
            "size": row["size"],
            "received_at": row["receivedAt"],
            "is_read": row["keywords"].get("$seen", False),
            "is_starred": row["keywords"].get("$flagged", False),
            "folders": row["mailboxes"],
        }
        for row in rows
    ]
    manifest = {
        "id": identifier(job_id, version=7),
        "target_link_id": identifier(target),
        "fallback_received_at": utc(fallback),
        "entries": entries,
    }
    if sum(row["size"] for row in entries) > 2 * 1024**3:
        raise TransferError("import_batch_limit")
    if len(json_bytes(manifest)) > MANIFEST_LIMIT:
        raise TransferError("manifest_too_large")
    dates = [manifest["fallback_received_at"], *[row["received_at"] for row in entries]]
    # PostgreSQL timestamps preserve microseconds; reject finer source dates
    # before the target write instead of silently rounding the mail sort date.
    for date in dates:
        fraction = re.search(r"\.(\d+)Z$", utc(date))
        if fraction and len(fraction[1]) > 6:
            raise TransferError("unsupported_date_precision")
    for row in entries:
        if not 0 < row["size"] <= archive.LIMIT:
            raise TransferError("message_size_limit")
        if len(row["folders"]) > 32 or any(
            len(folder.encode()) > 1024
            or any(ord(c) < 32 or 127 <= ord(c) < 160 for c in folder)
            for folder in row["folders"]
        ):
            raise TransferError("invalid_folder_mapping")
    return manifest


def plan(db, output, api, target, mapping=None, fallback=None):
    before = inventory(db)
    rows = source_rows(db, mapping, fallback)
    if inventory(db) != before:
        raise TransferError("archive_changed")
    created = dt.datetime.now(dt.UTC).isoformat()
    manifest = manifest_from_rows(rows, target, job_uuid(), fallback or created)
    value = {
        "version": 1,
        "kind": "rox_historical_import",
        "api": endpoint(api),
        "manifest": manifest,
        "inventory_sha256": archive.digest(json_bytes(before)),
        "source_rows": rows,
        "created_at": created,
        "unapplied_keywords": sorted(
            {
                key
                for row in rows
                for key in row["keywords"]
                if key not in ("$seen", "$flagged")
            }
        ),
    }
    write_private(output, value)
    return {
        "planned": len(rows),
        "bytes": sum(row["size"] for row in rows),
        "job": manifest["id"],
        "unapplied_keyword_count": len(value["unapplied_keywords"]),
    }


def load_plan(path, db):
    value = private_json(path)
    if (
        type(value.get("version")) is not int
        or value["version"] != 1
        or value.get("kind") != "rox_historical_import"
    ):
        raise TransferError("invalid_plan")
    manifest = value.get("manifest")
    if not isinstance(manifest, dict) or set(manifest) != {
        "id",
        "target_link_id",
        "fallback_received_at",
        "entries",
    }:
        raise TransferError("invalid_plan")
    if (
        manifest_from_rows(
            value.get("source_rows"),
            manifest["target_link_id"],
            manifest["id"],
            manifest["fallback_received_at"],
        )
        != manifest
    ):
        raise TransferError("plan_metadata_changed")
    source = inventory(db)
    if archive.digest(json_bytes(source)) != value.get("inventory_sha256"):
        raise TransferError("archive_changed")
    expected = {row["key"]: row for row in source}
    if len(value["source_rows"]) != len(expected):
        raise TransferError("plan_inventory_mismatch")
    seen = set()
    for row in value["source_rows"]:
        if row["key"] in seen or row["key"] not in expected:
            raise TransferError("plan_inventory_mismatch")
        seen.add(row["key"])
        if any(row.get(key) != item for key, item in expected[row["key"]].items()):
            raise TransferError("plan_inventory_mismatch")
    endpoint(value["api"])
    return value


class RoxClient(HttpTransport):
    def __init__(self, base, auth_file, *, allow_loopback_http=False):
        auth = private_json(auth_file, limit=CREDENTIAL_LIMIT)
        if (
            set(auth) != {"bearer"}
            or not isinstance(auth["bearer"], str)
            or not auth["bearer"]
        ):
            raise TransferError("personal_session_required")
        self.base = endpoint(base)
        super().__init__(
            self.base,
            "Bearer " + auth["bearer"],
            allow_loopback_http=allow_loopback_http,
        )

    def job(self, manifest):
        return self.request("GET", self.base + "/email/imports/" + manifest["id"])

    def control(self, manifest, action):
        return self.request(
            "POST",
            self.base + "/email/imports/" + manifest["id"] + "/control",
            json_bytes({"action": action}),
        )


def receipt(job, manifest):
    if (
        job.get("id") != manifest["id"]
        or job.get("target_link_id") != manifest["target_link_id"]
    ):
        raise TransferError("destination_changed")
    if utc(job["fallback_received_at"]) != manifest["fallback_received_at"]:
        raise TransferError("manifest_changed")
    items = job.get("entries")
    if not isinstance(items, list) or len(items) != len(manifest["entries"]):
        raise TransferError("invalid_receipt")
    for item, expected in zip(items, manifest["entries"], strict=True):
        if not isinstance(item, dict) or not isinstance(item.get("entry"), dict):
            raise TransferError("invalid_receipt")
        actual = dict(item["entry"])
        expected = dict(expected)
        for entry in (actual, expected):
            if entry.get("received_at") is not None:
                entry["received_at"] = utc(entry["received_at"])
        if actual != expected:
            raise TransferError("manifest_changed")
        if item.get("state") not in ("pending", "imported", "failed"):
            raise TransferError("invalid_receipt")
        if item["state"] == "imported":
            identifier(item.get("message_id"))
            identifier(item.get("thread_id"))
            if type(item.get("deleted")) is not bool:
                raise TransferError("invalid_receipt")
    if job.get("state") not in (
        "planned",
        "running",
        "paused",
        "completed",
        "cancelled",
    ):
        raise TransferError("invalid_receipt")
    return items


def execute(db, value, client, *, verify_only=False, resume=False):
    manifest = value["manifest"]
    if client.base != value["api"]:
        raise TransferError("destination_changed")
    if verify_only:
        job = client.job(manifest)
    else:
        job = client.request(
            "POST", client.base + "/email/imports", json_bytes(manifest)
        )
    receipt(job, manifest)
    if not verify_only:
        if job["state"] == "planned":
            job = client.control(manifest, "start")
        elif job["state"] == "paused" and resume:
            job = client.control(manifest, "resume")
        elif job["state"] == "paused":
            raise TransferError("import_paused_use_resume")
        elif job["state"] == "cancelled":
            raise TransferError("import_cancelled")
    outcomes = []
    with closing(archive.connect(db, False)) as conn:
        for index, entry in enumerate(manifest["entries"]):
            item = receipt(job, manifest)[index]
            if (
                item["state"] == "pending"
                and not verify_only
                and job["state"] == "running"
            ):
                raw = conn.execute(
                    "SELECT data FROM item JOIN blob USING(h) WHERE k=?",
                    (entry["key"],),
                ).fetchone()
                if (
                    raw is None
                    or len(raw[0]) != entry["size"]
                    or archive.digest(raw[0]) != entry["sha256"]
                ):
                    raise TransferError("archive_changed")
                try:
                    job = client.request(
                        "PUT",
                        client.base
                        + "/email/imports/"
                        + manifest["id"]
                        + "/items/"
                        + entry["key"],
                        raw[0],
                        mime="application/octet-stream",
                    )
                except TransferError:
                    # A missing response is ambiguous. Consult the same durable
                    # job before deciding whether any message needs uploading.
                    job = client.job(manifest)
                item = receipt(job, manifest)[index]
            status = item["state"]
            if status == "imported":
                if item["deleted"]:
                    status = "deleted_after_import"
                else:
                    try:
                        raw = client.request(
                            "GET",
                            client.base
                            + "/email/messages/"
                            + item["message_id"]
                            + "/eml",
                            binary=True,
                        )
                        status = (
                            "verified"
                            if len(raw) == entry["size"]
                            and archive.digest(raw) == entry["sha256"]
                            else "source_mismatch"
                        )
                    except TransferError as error:
                        status = str(error)
            outcome = {"ref": entry["key"], "status": status}
            error = item.get("error")
            if isinstance(error, str) and re.fullmatch("[a-zA-Z0-9_]{1,64}", error):
                outcome["error"] = error
            outcomes.append(outcome)
    counts = {
        state: sum(item["status"] == state for item in outcomes)
        for state in sorted({item["status"] for item in outcomes})
    }
    return {
        "ok": all(item["status"] == "verified" for item in outcomes),
        "job": manifest["id"],
        "mode": "verify" if verify_only else "apply",
        "state": job["state"],
        "counts": counts,
        "items": outcomes,
    }


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    make = commands.add_parser("plan")
    make.add_argument("archive")
    make.add_argument("plan")
    make.add_argument("--api", required=True)
    make.add_argument("--mailbox", required=True)
    make.add_argument("--mapping")
    make.add_argument("--fallback-date")
    for name in ("apply", "verify", "pause", "resume", "cancel"):
        command = commands.add_parser(name)
        command.add_argument("archive")
        command.add_argument("plan")
        command.add_argument("--credentials", required=True)
        command.add_argument("--allow-loopback-http", action="store_true")
    args = parser.parse_args()
    try:
        if args.command == "plan":
            result = plan(
                args.archive,
                args.plan,
                args.api,
                args.mailbox,
                args.mapping,
                args.fallback_date,
            )
        else:
            value = load_plan(args.plan, args.archive)
            client = RoxClient(
                value["api"],
                args.credentials,
                allow_loopback_http=args.allow_loopback_http,
            )
            if args.command in ("pause", "cancel"):
                job = client.control(value["manifest"], args.command)
                receipt(job, value["manifest"])
                result = {"job": job["id"], "state": job["state"]}
            else:
                result = execute(
                    args.archive,
                    value,
                    client,
                    verify_only=args.command == "verify",
                    resume=args.command == "resume",
                )
            result.update(run=client.trace_id, phases=client.events)
        print(json.dumps(result, indent=2))
        return 0 if result.get("ok", True) else 2
    except KeyboardInterrupt:
        print(json.dumps({"ok": False, "error": "interrupted_resume_same_plan"}))
        return 130
    except (ValueError, OSError, sqlite3.Error, KeyError, TypeError) as error:
        code = (
            str(error)
            if isinstance(error, TransferError)
            and re.fullmatch("[a-zA-Z0-9_]+", str(error))
            else type(error).__name__
        )
        print(json.dumps({"ok": False, "error": code}))
        return 1


if __name__ == "__main__":
    sys.exit(main())
