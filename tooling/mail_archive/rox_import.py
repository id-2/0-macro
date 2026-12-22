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
# The service applies Inbox, Sent and Drafts itself; any other system label ID
# as a folder name would collide with the mailbox's own system labels.
RESERVED_FOLDERS = {"TRASH", "SPAM", "UNREAD", "STARRED", "IMPORTANT"}
LABEL_NAME_LIMIT = 255
JOB_STATES = ("planned", "running", "paused", "completed", "cancelled", "rolled_back")
REF = "[A-Za-z0-9._-]{1,128}"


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
    if (
        "?" in value
        or "#" in value
        or parts.query
        or any(ord(c) < 33 or ord(c) == 127 for c in value)
    ):
        raise TransferError("invalid_url")
    return value.rstrip("/")


def source_cursor(source, cursor=False):
    """Validate the snapshot's source identity and per-folder UID ranges.

    A manifest names each folder once; a Rox cursor keeps one position per
    folder and UIDVALIDITY.
    """
    if (
        type(source) is not dict
        or set(source) != {"key", "folders"}
        or not isinstance(source["key"], str)
        or not re.fullmatch(REF, source["key"])
        or type(source["folders"]) is not list
        or len(source["folders"]) > 256
    ):
        raise TransferError("invalid_source_cursor")
    for folder in source["folders"]:
        if (
            type(folder) is not dict
            or not {"folder", "uidvalidity", "last_uid"}
            <= set(folder)
            <= {"folder", "uidvalidity", "last_uid", "after_uid"}
            or not isinstance(folder["folder"], str)
            or not re.fullmatch(REF, folder["folder"])
            or type(folder["uidvalidity"]) is not int
            or type(folder["last_uid"]) is not int
            or type(folder.get("after_uid", 0)) is not int
            or not 0 < folder["uidvalidity"] < 2**32
            or not 0 <= folder.get("after_uid", 0) <= folder["last_uid"] < 2**32
        ):
            raise TransferError("invalid_source_cursor")
    names = {
        (folder["folder"], folder["uidvalidity"] if cursor else None)
        for folder in source["folders"]
    }
    if len(names) != len(source["folders"]):
        raise TransferError("invalid_source_cursor")
    return source

def manifest_from_rows(rows, target, job_id, fallback, source=None):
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
    if source is not None:
        # Rox skips occurrences an earlier job of this source imported and
        # keeps the folder positions for the next catch-up.
        manifest["source"] = source_cursor(source)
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


def check_new_folders(manifest):
    """Refuse folders the service cannot rebuild, only when planning a new job.

    A saved plan is never re-validated this way, so an older frozen plan stays
    resumable; the service keeps such paths as provenance only.
    """
    for row in manifest["entries"]:
        if any(
            folder in RESERVED_FOLDERS
            or folder.startswith("CATEGORY_")
            or len(folder) > LABEL_NAME_LIMIT
            for folder in row["folders"]
        ):
            raise TransferError("reserved_folder_name")


def plan(db, output, api, target, mapping=None, fallback=None):
    api_url = endpoint(api)
    identifier(target)
    if fallback is not None:
        utc(fallback)
    with closing(archive.connect(db, False)) as conn:
        count = conn.execute("SELECT COUNT(*) FROM item").fetchone()[0]
    if count == 0:
        raise TransferError("archive_empty")
    if count > 1000:
        raise TransferError("import_batch_limit")
    before = inventory(db)
    rows = source_rows(db, mapping, fallback)
    if inventory(db) != before:
        raise TransferError("archive_changed")
    source = private_json(mapping).get("source") if mapping else None
    created = dt.datetime.now(dt.UTC).isoformat()
    manifest = manifest_from_rows(
        rows, target, job_uuid(), fallback or created, source
    )
    check_new_folders(manifest)
    value = {
        "version": 1,
        "kind": "rox_historical_import",
        "api": api_url,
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
    if not isinstance(manifest, dict) or set(manifest) - {"source"} != {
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
            manifest.get("source"),
        )
        != manifest
    ):
        raise TransferError("plan_metadata_changed")
    endpoint(value.get("api"))
    with closing(archive.connect(db, False)) as conn:
        count = conn.execute("SELECT COUNT(*) FROM item").fetchone()[0]
    if count != len(value["source_rows"]):
        raise TransferError("archive_changed")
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

    def item(self, manifest, key):
        return self.request(
            "GET",
            self.base + "/email/imports/" + manifest["id"] + "/items/" + key,
        )

    def control(self, manifest, action):
        return self.request(
            "POST",
            self.base + "/email/imports/" + manifest["id"] + "/control",
            json_bytes({"action": action}),
        )

    def cursor(self, manifest):
        return self.request(
            "GET",
            self.base
            + "/email/imports/sources/"
            + manifest["source"]["key"]
            + "?target_link_id="
            + manifest["target_link_id"],
        )

    def rollback(self, manifest, *, preview):
        url = self.base + "/email/imports/" + manifest["id"] + "/rollback"
        return self.request("GET", url) if preview else self.request("POST", url, b"")

def rollback_report(report, manifest):
    """Validate a rollback report; kept messages are named by occurrence key."""
    keys = {entry["key"] for entry in manifest["entries"]}
    if (
        not isinstance(report, dict)
        or report.get("job_id") != manifest["id"]
        or report.get("state") not in JOB_STATES
        or type(report.get("preview")) is not bool
        or any(
            type(report.get(field)) is not int or report[field] < 0
            for field in ("removed", "duplicates", "already_deleted")
        )
        or not isinstance(report.get("kept"), list)
    ):
        raise TransferError("invalid_receipt")
    for kept in report["kept"]:
        if not isinstance(kept, dict) or kept.get("key") not in keys:
            raise TransferError("invalid_receipt")
        try:
            identifier(kept.get("message_id"))
        except TransferError:
            raise TransferError("invalid_receipt") from None
    return {
        "job": manifest["id"],
        "state": report["state"],
        "preview": report["preview"],
        "removed": report["removed"],
        "duplicates": report["duplicates"],
        "already_deleted": report["already_deleted"],
        "kept": [{"ref": kept["key"], "reason": "changed_since_import"} for kept in report["kept"]],
    }

def load_saved_plan(path):
    """Read a plan for job-level commands that never touch the archive."""
    value = private_json(path)
    manifest = value.get("manifest")
    if (
        type(value.get("version")) is not int
        or value["version"] != 1
        or value.get("kind") != "rox_historical_import"
        or not isinstance(manifest, dict)
        or not isinstance(manifest.get("entries"), list)
    ):
        raise TransferError("invalid_plan")
    identifier(manifest.get("id"), version=7)
    identifier(manifest.get("target_link_id"))
    if "source" in manifest:
        source_cursor(manifest["source"])
    endpoint(value.get("api"))
    return value


def validate_item(item, expected):
    """Bind a receipt to one immutable occurrence, including all metadata."""
    if not isinstance(item, dict) or not isinstance(item.get("entry"), dict):
        raise TransferError("invalid_receipt")
    actual = dict(item["entry"])
    expected = dict(expected)
    if (
        type(actual.get("size")) is not int
        or type(actual.get("is_read")) is not bool
        or type(actual.get("is_starred")) is not bool
        or type(item.get("deleted")) is not bool
    ):
        raise TransferError("invalid_receipt")
    try:
        for entry in (actual, expected):
            if entry.get("received_at") is not None:
                entry["received_at"] = utc(entry["received_at"])
    except TransferError:
        raise TransferError("invalid_receipt") from None
    if actual != expected:
        raise TransferError("manifest_changed")
    if item.get("state") not in ("pending", "imported", "failed"):
        raise TransferError("invalid_receipt")
    error = item.get("error")
    if error is not None and (
        not isinstance(error, str) or not re.fullmatch("[a-zA-Z0-9_]{1,64}", error)
    ):
        raise TransferError("invalid_receipt")
    if item["state"] == "imported":
        try:
            identifier(item.get("message_id"))
            identifier(item.get("thread_id"))
        except TransferError:
            raise TransferError("invalid_receipt") from None
        if error is not None:
            raise TransferError("invalid_receipt")
    elif (
        item.get("message_id") is not None
        or item.get("thread_id") is not None
        or item["deleted"]
    ):
        raise TransferError("invalid_receipt")
    return item


def receipt(job, manifest):
    """Validate a full report at a job boundary, never per uploaded item."""
    if not isinstance(job, dict):
        raise TransferError("invalid_receipt")
    if (
        job.get("id") != manifest["id"]
        or job.get("target_link_id") != manifest["target_link_id"]
    ):
        raise TransferError("destination_changed")
    try:
        fallback = utc(job.get("fallback_received_at"))
    except TransferError:
        raise TransferError("invalid_receipt") from None
    if fallback != manifest["fallback_received_at"]:
        raise TransferError("manifest_changed")
    items = job.get("entries")
    if items is None and "entries" not in job:
        items = job.get("items")
    if not isinstance(items, list) or len(items) != len(manifest["entries"]):
        raise TransferError("invalid_receipt")
    for item, expected in zip(items, manifest["entries"], strict=True):
        validate_item(item, expected)
    if job.get("state") not in JOB_STATES:
        raise TransferError("invalid_receipt")
    return items


def item_receipt(response, manifest, expected):
    """Validate the bounded PUT/GET item shape before replacing one local item."""
    if not isinstance(response, dict) or not {
        "job_id",
        "target_link_id",
        "job_state",
        "item",
        "updated_at",
    }.issubset(response):
        raise TransferError("invalid_receipt")
    if (
        response["job_id"] != manifest["id"]
        or response["target_link_id"] != manifest["target_link_id"]
    ):
        raise TransferError("destination_changed")
    if response["job_state"] not in JOB_STATES:
        raise TransferError("invalid_receipt")
    try:
        utc(response["updated_at"])
    except TransferError:
        raise TransferError("invalid_receipt") from None
    # updated_at is a database transaction timestamp, not a monotonic revision.
    return validate_item(response["item"], expected)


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
    items = receipt(job, manifest)
    if not verify_only:
        if job["state"] == "planned":
            job = client.control(manifest, "start")
            items = receipt(job, manifest)
        elif job["state"] == "paused" and resume:
            job = client.control(manifest, "resume")
            items = receipt(job, manifest)
        elif job["state"] == "paused":
            raise TransferError("import_paused_use_resume")
        elif job["state"] == "cancelled":
            raise TransferError("import_cancelled")
        elif job["state"] == "rolled_back":
            raise TransferError("import_rolled_back")
    put_errors = {}
    if not verify_only and job["state"] == "running":
        attempted_upload = False
        item_endpoint = True
        with closing(archive.connect(db, False)) as conn:
            for index, entry in enumerate(manifest["entries"]):
                if items[index]["state"] != "pending":
                    continue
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
                attempted_upload = True
                try:
                    response = client.request(
                        "PUT",
                        client.base
                        + "/email/imports/"
                        + manifest["id"]
                        + "/items/"
                        + entry["key"]
                        + "?receipt=item",
                        raw[0],
                        mime="application/octet-stream",
                    )
                except TransferError as error:
                    if re.fullmatch("[a-zA-Z0-9_]{1,64}", str(error)):
                        put_errors[entry["key"]] = str(error)
                    # Reconcile this occurrence without retransmitting bytes.
                    # Fall back to GET /email/imports/{id} when the server has
                    # not yet deployed the per-item GET endpoint.
                    if item_endpoint:
                        try:
                            response = client.item(manifest, entry["key"])
                        except TransferError as item_error:
                            if str(item_error) not in ("http_404", "http_405"):
                                raise
                            item_endpoint = False
                            response = client.job(manifest)
                    else:
                        response = client.job(manifest)
                if (
                    isinstance(response, dict)
                    and "item" not in response
                    and ("entries" in response or "items" in response)
                ):
                    items = receipt(response, manifest)
                    job = response
                    item_endpoint = False
                else:
                    items[index] = item_receipt(response, manifest, entry)
                    job["state"] = response["job_state"]
                if job["state"] != "running":
                    break
        if attempted_upload:
            # Other devices may have changed items we did not upload. Refresh
            # once after the loop (including pause/cancel/completion) before
            # verifying and reporting the whole job. This never restarts writes.
            job = client.job(manifest)
            items = receipt(job, manifest)

    outcomes = []
    counts = {}
    for entry, item in zip(manifest["entries"], items, strict=True):
        status = item["state"]
        if status == "imported":
            if item["deleted"]:
                status = "deleted_after_import"
            elif item.get("duplicate") is True:
                # An earlier job of this source holds the occurrence.
                status = "already_imported"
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
        if item.get("error") is not None:
            outcome["error"] = item["error"]
        elif status == "pending" and entry["key"] in put_errors:
            outcome["error"] = put_errors[entry["key"]]
        outcomes.append(outcome)
        counts[status] = counts.get(status, 0) + 1
    return {
        "ok": all(
            item["status"] in ("verified", "already_imported") for item in outcomes
        ),
        "job": manifest["id"],
        "mode": "verify" if verify_only else "apply",
        "state": job["state"],
        "counts": dict(sorted(counts.items())),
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
    for name in ("cursor", "rollback"):
        command = commands.add_parser(name)
        command.add_argument("plan")
        command.add_argument("--credentials", required=True)
        command.add_argument("--allow-loopback-http", action="store_true")
        if name == "cursor":
            command.add_argument("--output", required=True)
        else:
            command.add_argument("--preview", action="store_true")
    args = parser.parse_args()
    try:
        if args.command in ("cursor", "rollback"):
            value = load_saved_plan(args.plan)
            client = RoxClient(
                value["api"],
                args.credentials,
                allow_loopback_http=args.allow_loopback_http,
            )
            manifest = value["manifest"]
            if args.command == "rollback":
                result = rollback_report(
                    client.rollback(manifest, preview=args.preview), manifest
                )
            else:
                if "source" not in manifest:
                    raise TransferError("plan_has_no_source")
                cursor = client.cursor(manifest)
                if (
                    not isinstance(cursor, dict)
                    or cursor.get("source_key") != manifest["source"]["key"]
                    or cursor.get("target_link_id") != manifest["target_link_id"]
                ):
                    raise TransferError("invalid_receipt")
                source_cursor(
                    {"key": cursor["source_key"], "folders": cursor.get("folders")},
                    cursor=True,
                )
                write_private(args.output, cursor)
                result = {"source_folders": len(cursor["folders"])}
            result.update(run=client.trace_id, phases=client.events)
        elif args.command == "plan":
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
