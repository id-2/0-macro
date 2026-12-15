"""Plan, transfer and independently verify staged mail in a JMAP account."""

import argparse
import datetime as dt
import email.utils
import fcntl
import json
import os
import re
import sqlite3
import sys
import tempfile
import time
import uuid
from contextlib import closing
from email import policy
from email.parser import BytesParser
from pathlib import Path

import archive
from jmap_client import (
    LIMIT,
    Client,
    TransferError,
    normalize_keywords,
    origin,
    private_json,
)

JOURNAL_ID = 0x524A4D50
UTC = dt.UTC
NO_CHANGE_METHOD_ERRORS = {
    "method_serverUnavailable",
    "method_accountNotFound",
    "method_accountReadOnly",
    "method_invalidArguments",
    "method_invalidResultReference",
    "method_forbidden",
    "method_unknownCapability",
    "method_unknownMethod",
    "method_requestTooLarge",
}


def json_bytes(value):
    return json.dumps(
        value, ensure_ascii=True, sort_keys=True, separators=(",", ":")
    ).encode()


def write_private(path, value):
    path = Path(path)
    encoded = (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode("utf-8")
    if len(encoded) > LIMIT:
        raise TransferError("file_too_large")
    if path.exists() or path.is_symlink():
        raise FileExistsError(path)
    fd, temporary = tempfile.mkstemp(prefix=".pending-", dir=path.parent)
    try:
        os.fchmod(fd, 0o600)
        with os.fdopen(fd, "wb") as stream:
            stream.write(encoded)
            stream.flush()
            os.fsync(stream.fileno())
        os.link(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def utc(value):
    if not isinstance(value, str):
        raise TransferError("date_required")
    # Keep the fractional part as decimal text. datetime alone silently drops
    # precision beyond microseconds, which could hide a changed receivedAt.
    match = re.fullmatch(
        r"(\d{4}-\d{2}-\d{2}[Tt]\d{2}:\d{2}:\d{2})(?:\.(\d{1,100}))?"
        r"([Zz]|[+-]\d{2}:\d{2})",
        value,
        flags=re.ASCII,
    )
    if match is None:
        raise TransferError("invalid_date")
    try:
        zone = match[3]
        if zone.upper() != "Z" and (int(zone[1:3]) > 23 or int(zone[4:]) > 59):
            raise ValueError()
        date = dt.datetime.fromisoformat((match[1] + match[3]).upper())
        if date.tzinfo is None:
            raise ValueError()
        normalized = (
            date.astimezone(UTC).isoformat(timespec="seconds").removesuffix("+00:00")
        )
    except (ValueError, OverflowError):
        raise TransferError("invalid_date") from None
    fraction = (match[2] or "").rstrip("0")
    return normalized + ("." + fraction if fraction else "") + "Z"


def metadata(raw, value, fallback_date, folder):
    result = {"mailboxes": [folder], "keywords": {}}
    if value is not None:
        if not isinstance(value, dict):
            raise TransferError("invalid_mapping_entry")
        result.update(
            {k: value[k] for k in ("mailboxes", "keywords", "receivedAt") if k in value}
        )
    if "receivedAt" not in result:
        message = BytesParser(policy=policy.default).parsebytes(raw, headersonly=True)
        try:
            date = email.utils.parsedate_to_datetime(str(message["Date"]))
            if date.tzinfo is None:
                raise ValueError()
            result["receivedAt"] = date.astimezone(UTC).isoformat()
            result["date_source"] = "message_date"
        except (ValueError, TypeError, IndexError, OverflowError):
            if fallback_date is None:
                raise TransferError("date_required") from None
            result["receivedAt"] = fallback_date
            result["date_source"] = "explicit_fallback"
    else:
        result["date_source"] = "source_metadata"
    result["receivedAt"] = utc(result["receivedAt"])
    folders = result["mailboxes"]
    if (
        not isinstance(folders, list)
        or not folders
        or any(
            not isinstance(f, str) or not f or any(ord(c) < 32 for c in f)
            for f in folders
        )
    ):
        raise TransferError("invalid_folder_mapping")
    for name in folders:
        if any(
            not part or part in (".", "..") or len(part.encode()) > 200
            for part in name.split("/")
        ):
            raise TransferError("invalid_folder_mapping")
    result["keywords"] = normalize_keywords(result["keywords"])
    result["mailboxes"] = sorted(set(folders))
    return result


def inventory(db):
    rows = []
    with closing(archive.connect(db, False)) as conn:
        conn.execute("BEGIN")
        if conn.execute("PRAGMA foreign_key_check").fetchone():
            raise TransferError("archive_integrity_error")
        for key, content_hash, meta, meta_hash, catalogue in conn.execute(
            "SELECT k,h,meta,mh,catalog_id FROM item ORDER BY k"
        ):
            if (
                not isinstance(key, str)
                or not re.fullmatch("[0-9a-f]{64}", key)
                or archive.digest(meta) != meta_hash
            ):
                raise TransferError("archive_integrity_error")
            raw = conn.execute(
                "SELECT data FROM blob WHERE h=?", (content_hash,)
            ).fetchone()
            if raw is None or archive.digest(raw[0]) != content_hash:
                raise TransferError("archive_integrity_error")
            entry = {
                "key": key,
                "sha256": content_hash,
                "size": len(raw[0]),
                "metadata_sha256": meta_hash,
            }
            if catalogue is not None:
                labels, label_hash = conn.execute(
                    "SELECT labels,lh FROM catalog WHERE k=?", (catalogue,)
                ).fetchone()
                if archive.digest(labels) != label_hash:
                    raise TransferError("archive_integrity_error")
                entry["catalogue_sha256"] = label_hash
            rows.append(entry)
    if not rows:
        raise TransferError("archive_empty")
    return rows


def source_rows(db, mapping=None, fallback_date=None):
    """Validate archive occurrences and explicit metadata before a target write."""
    rows = inventory(db)
    mapped = {}
    if mapping:
        mapped_file = private_json(mapping)
        if (
            type(mapped_file.get("version")) is not int
            or mapped_file["version"] != 1
            or mapped_file.get("complete") is not True
            or mapped_file.get("source_errors") != []
        ):
            raise TransferError("source_snapshot_incomplete")
        mapped = mapped_file.get("entries")
        if not isinstance(mapped, dict) or set(mapped) != {r["key"] for r in rows}:
            raise TransferError("mapping_inventory_mismatch")
        if any(not isinstance(v, dict) for v in mapped.values()):
            raise TransferError("invalid_mapping_entry")
    with closing(archive.connect(db, False)) as conn:
        for row in rows:
            raw, meta = conn.execute(
                "SELECT data,meta FROM item JOIN blob USING(h) WHERE k=?", (row["key"],)
            ).fetchone()
            if meta and (
                row["key"] not in mapped
                or not {"mailboxes", "keywords", "receivedAt"}.issubset(
                    mapped[row["key"]]
                )
            ):
                raise TransferError("provider_metadata_mapping_required")
            item_mapping = mapped.get(row["key"])
            if item_mapping and (
                item_mapping.get("sha256", row["sha256"]) != row["sha256"]
                or item_mapping.get("size", row["size"]) != row["size"]
            ):
                raise TransferError("mapping_content_mismatch")
            row.update(metadata(raw, item_mapping, fallback_date, "Archive"))
            if item_mapping is not None:
                row["source_metadata"] = {
                    k: item_mapping[k]
                    for k in ("source_ref", "source_flags")
                    if k in item_mapping
                }
    return rows


def make_plan(db, client, output, mapping=None, fallback_date=None):
    rows = source_rows(db, mapping, fallback_date)
    plan_id = uuid.uuid4().hex
    folders = set()
    for row in rows:
        row["marker"] = "rox-import-" + archive.key(plan_id, row["key"])[:32]
        row["keywords"][row["marker"]] = True
        for folder in row["mailboxes"]:
            parts = folder.split("/")
            folders.update("/".join(parts[:i]) for i in range(1, len(parts) + 1))
    # A unique parent prevents a plan from modifying pre-existing folder rules.
    root_name = "Imported-" + plan_id[:12]
    existing = client.mailboxes()
    if any(r.get("name") == root_name and r.get("parentId") is None for r in existing):
        raise TransferError("destination_folder_exists")
    result = {
        "version": 1,
        "id": plan_id,
        "session_url": client.session_url,
        "account_id": client.account_id,
        "endpoints": client.endpoints,
        "root_name": root_name,
        "folders": sorted(folders, key=lambda x: (x.count("/"), x)),
        "inventory_sha256": archive.digest(json_bytes(inventory(db))),
        "entries": rows,
        "created_at": dt.datetime.now(UTC).isoformat(),
    }
    write_private(output, result)
    return {
        "planned": len(rows),
        "bytes": sum(r["size"] for r in rows),
        "folders": len(folders),
        "plan": plan_id,
    }


def read_plan(path):
    plan = private_json(path)
    if (
        type(plan.get("version")) is not int
        or plan["version"] != 1
        or not isinstance(plan.get("entries"), list)
        or not plan["entries"]
    ):
        raise TransferError("invalid_plan")
    if not isinstance(plan.get("id"), str) or not re.fullmatch(
        "[0-9a-f]{32}", plan["id"]
    ):
        raise TransferError("invalid_plan")
    endpoints = plan.get("endpoints")
    if (
        not isinstance(plan.get("session_url"), str)
        or not isinstance(plan.get("account_id"), str)
        or not plan["account_id"]
        or not isinstance(endpoints, dict)
        or set(endpoints) != {"apiUrl", "uploadUrl", "downloadUrl"}
        or not isinstance(plan.get("inventory_sha256"), str)
        or not re.fullmatch("[0-9a-f]{64}", plan["inventory_sha256"])
        or not isinstance(plan.get("folders"), list)
        or any(not isinstance(folder, str) for folder in plan["folders"])
        or not isinstance(plan.get("root_name"), str)
    ):
        raise TransferError("invalid_plan")
    try:
        plan_origin = origin(plan["session_url"])
        if any(
            not isinstance(url, str) or origin(url) != plan_origin
            for url in endpoints.values()
        ):
            raise TransferError("invalid_plan")
    except TransferError:
        raise TransferError("invalid_plan") from None
    return plan


def validate_plan(plan, source):
    entries = plan["entries"]
    if any(
        not isinstance(row, dict) or not isinstance(row.get("key"), str)
        for row in entries
    ):
        raise TransferError("invalid_plan_entry")
    keys = [row["key"] for row in entries]
    if len(keys) != len(set(keys)) or set(keys) != {row["key"] for row in source}:
        raise TransferError("plan_inventory_mismatch")
    source_by_key = {row["key"]: row for row in source}
    folders = set()
    for row in entries:
        if any(row.get(k) != v for k, v in source_by_key[row["key"]].items()):
            raise TransferError("plan_inventory_mismatch")
        if not {"mailboxes", "keywords", "receivedAt"}.issubset(row):
            raise TransferError("plan_metadata_missing")
        canonical = metadata(b"", row, None, "Archive")
        if (
            canonical["keywords"] != row["keywords"]
            or canonical["receivedAt"] != row["receivedAt"]
        ):
            raise TransferError("plan_metadata_not_canonical")
        marker = "rox-import-" + archive.key(plan["id"], row["key"])[:32]
        if row.get("marker") != marker or row["keywords"].get(marker) is not True:
            raise TransferError("plan_marker_changed")
        for folder in row["mailboxes"]:
            parts = folder.split("/")
            folders.update("/".join(parts[:i]) for i in range(1, len(parts) + 1))
    if (
        plan.get("folders") != sorted(folders, key=lambda x: (x.count("/"), x))
        or plan.get("root_name") != "Imported-" + plan["id"][:12]
    ):
        raise TransferError("plan_folders_changed")


class Journal:
    def __init__(self, path, plan):
        path = Path(path)
        if path.is_symlink() or (path.exists() and not path.is_file()):
            raise TransferError("invalid_journal")
        self.lock_path = Path(str(path) + ".lock")
        # The kernel releases this lock after a crash. Keep its inode between runs.
        self.lock = os.open(
            self.lock_path, os.O_WRONLY | os.O_CREAT | os.O_NOFOLLOW, 0o600
        )
        try:
            fcntl.flock(self.lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            os.close(self.lock)
            raise TransferError("journal_locked") from None
        except Exception:
            os.close(self.lock)
            raise
        new = False
        self.conn = None
        try:
            if path.is_symlink() or (path.exists() and not path.is_file()):
                raise TransferError("invalid_journal")
            new = not path.exists()
            if new:
                os.close(
                    os.open(
                        path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600
                    )
                )
            if os.name == "posix" and path.stat().st_mode & 0o077:
                raise TransferError("file_not_private")
            self.conn = sqlite3.connect(path)
            self.conn.execute("PRAGMA trusted_schema=OFF")
            self.conn.execute("PRAGMA synchronous=FULL")
            binding = archive.digest(json_bytes(plan))
            if new:
                self.conn.executescript(f"""
                    BEGIN IMMEDIATE;
                    PRAGMA application_id={JOURNAL_ID};
                    CREATE TABLE plan(hash TEXT NOT NULL);
                    CREATE TABLE folder(path TEXT PRIMARY KEY,id TEXT NOT NULL);
                    CREATE TABLE delivery(k TEXT PRIMARY KEY, stage TEXT NOT NULL,id TEXT,reason TEXT);
                    INSERT INTO plan VALUES('{binding}');
                    COMMIT;
                """)
            if self.conn.execute("PRAGMA application_id").fetchone()[
                0
            ] != JOURNAL_ID or self.conn.execute(
                "SELECT hash FROM plan"
            ).fetchall() != [(binding,)]:
                raise TransferError("journal_plan_mismatch")
        except Exception:
            if self.conn is not None:
                self.conn.close()
            if new:
                path.unlink(missing_ok=True)
            os.close(self.lock)
            raise

    def set(self, key, stage, email_id=None, reason=None):
        with self.conn:
            self.conn.execute(
                "INSERT INTO delivery VALUES(?,?,?,?) ON CONFLICT(k) DO UPDATE SET stage=excluded.stage,id=excluded.id,reason=excluded.reason",
                (key, stage, email_id, reason),
            )

    def get(self, key):
        return self.conn.execute(
            "SELECT stage,id,reason FROM delivery WHERE k=?", (key,)
        ).fetchone()

    def close(self):
        self.conn.close()
        os.close(self.lock)


def response_entry(response, field, key, reason):
    """JMAP result maps may be null, but other non-object values are invalid."""
    values = response.get(field)
    if values is None:
        return None
    if not isinstance(values, dict):
        raise TransferError(reason)
    return values.get(key)


def ensure_folders(client, plan, journal, verify_only):
    known = dict(journal.conn.execute("SELECT path,id FROM folder"))
    remote = client.mailboxes()
    paths = [""] + plan["folders"]
    result = {}
    for path in paths:
        parent_path, _, name = path.rpartition("/")
        parent_id = result.get(parent_path) if path else None
        name = name if path else plan["root_name"]
        if path in known:
            matches = [
                m
                for m in remote
                if m.get("id") == known[path]
                and m.get("name") == name
                and m.get("parentId") == parent_id
            ]
        else:
            matches = [
                m
                for m in remote
                if m.get("name") == name and m.get("parentId") == parent_id
            ]
        if len(matches) > 1:
            raise TransferError("folder_conflict")
        if not matches:
            if path in known or verify_only:
                raise TransferError("folder_missing")
            created = client.call(
                "Mailbox/set",
                {"create": {"folder": {"name": name, "parentId": parent_id}}},
            )
            row = response_entry(created, "created", "folder", "folder_creation_failed")
            if not isinstance(row, dict) or not isinstance(row.get("id"), str):
                raise TransferError("folder_creation_failed")
            # Re-read so a writable existing object and a new object obey the same check.
            remote = client.mailboxes()
            matches = [
                m
                for m in remote
                if m.get("id") == row["id"]
                and m.get("name") == name
                and m.get("parentId") == parent_id
            ]
        if (
            len(matches) != 1
            or matches[0].get("myRights", {}).get("mayAddItems") is not True
        ):
            raise TransferError("folder_not_writable")
        folder_id = matches[0]["id"]
        if path not in known:
            with journal.conn:
                journal.conn.execute(
                    "INSERT INTO folder VALUES(?,?)", (path, folder_id)
                )
        result[path] = folder_id
    return result


def check_email(client, row, email_id, folders):
    saved = client.get_email(email_id)
    raw = client.download(saved["blobId"])
    if len(raw) != row["size"] or archive.digest(raw) != row["sha256"]:
        raise TransferError("content_mismatch")
    expected_folders = {folders[name]: True for name in row["mailboxes"]}
    keywords = saved.get("keywords")
    if not isinstance(keywords, dict):
        raise TransferError("metadata_mismatch")
    # Stalwart annotates attachment presence while preserving source flags.
    actual = {
        k: v
        for k, v in keywords.items()
        if k not in ("$hasattachment", "$hasnoattachment") or k in row["keywords"]
    }
    if (
        saved.get("mailboxIds") != expected_folders
        or actual != row["keywords"]
        or utc(saved.get("receivedAt")) != row["receivedAt"]
    ):
        raise TransferError("metadata_mismatch")


def transfer_one(client, row, raw, folders, journal, verify_only):
    key = row["key"]
    prev = journal.get(key)
    email_id = prev[1] if prev else None
    import_in_flight = False
    try:
        if email_id is None:
            email_id = client.lookup(row["marker"])
        if email_id is not None:
            check_email(client, row, email_id, folders)
            journal.set(key, "verified", email_id)
            return "verified_existing"
        if verify_only:
            raise TransferError("not_delivered")
        if prev and prev[0] in ("importing", "uncertain"):
            raise TransferError("uncertain_delivery")
        if prev and prev[0] not in ("rejected", "prepared"):
            raise TransferError("remote_changed")
        blob = client.upload(raw)
        journal.set(key, "importing")
        import_in_flight = True
        response = client.call(
            "Email/import",
            {
                "emails": {
                    "mail": {
                        "blobId": blob,
                        "mailboxIds": {folders[n]: True for n in row["mailboxes"]},
                        "keywords": row["keywords"],
                        "receivedAt": row["receivedAt"],
                    }
                }
            },
        )
        import_in_flight = False
        created = response_entry(response, "created", "mail", "invalid_import_response")
        rejected = response_entry(
            response, "notCreated", "mail", "invalid_import_response"
        )
        if (
            isinstance(created, dict)
            and isinstance(created.get("id"), str)
            and rejected is None
        ):
            email_id = created["id"]
            journal.set(key, "imported", email_id)
            check_email(client, row, email_id, folders)
            journal.set(key, "verified", email_id)
            return "verified_new"
        if created is None and isinstance(rejected, dict):
            code = rejected.get("type", "unknown")
            code = (
                code
                if isinstance(code, str) and re.fullmatch("[A-Za-z]{1,64}", code)
                else "unknown"
            )
            if code == "alreadyExists":
                existing = rejected.get("existingId")
                if isinstance(existing, str):
                    journal.set(key, "duplicate", existing, "alreadyExists")
                    check_email(client, row, existing, folders)
                    journal.set(key, "verified", existing)
                    return "verified_existing"
            journal.set(key, "rejected", reason="import_" + code)
            raise TransferError("import_" + code)
        raise TransferError("invalid_import_response")
    except TransferError as exc:
        current = journal.get(key)
        stage = current[0] if current else "prepared"
        if stage == "importing":
            # RFC 8620 section 3.6.2 guarantees confirmed method rejections made
            # no state changes; keep lost replies, partial failures and malformed
            # responses uncertain so they never blindly re-import.
            stage = (
                "rejected"
                if import_in_flight and str(exc) in NO_CHANGE_METHOD_ERRORS
                else "uncertain"
            )
        if email_id is not None and stage != "duplicate":
            stage = "changed"
        journal.set(key, stage, email_id or (current[1] if current else None), str(exc))
        return str(exc)


def execute(db, plan, client, journal_path, verify_only=False):
    if (
        client.endpoints != plan["endpoints"]
        or client.account_id != plan["account_id"]
        or client.session_url != plan["session_url"]
    ):
        raise TransferError("destination_changed")
    source = inventory(db)
    if archive.digest(json_bytes(source)) != plan["inventory_sha256"]:
        raise TransferError("archive_changed")
    validate_plan(plan, source)
    outcomes = []
    with closing(Journal(journal_path, plan)) as journal:
        folders = ensure_folders(client, plan, journal, verify_only)
        with closing(archive.connect(db, False)) as conn:
            for row in plan["entries"]:
                record = conn.execute(
                    "SELECT data FROM item JOIN blob USING(h) WHERE k=?", (row["key"],)
                ).fetchone()
                if record is None or archive.digest(record[0]) != row["sha256"]:
                    raise TransferError("archive_changed")
                state = transfer_one(
                    client, row, record[0], folders, journal, verify_only
                )
                outcomes.append({"ref": row["key"], "status": state})
    counts = {}
    for row in outcomes:
        counts[row["status"]] = counts.get(row["status"], 0) + 1
    return {
        "ok": all(r["status"].startswith("verified_") for r in outcomes),
        "mode": "verify" if verify_only else "apply",
        "counts": counts,
        "items": outcomes,
    }


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    plan_cmd = commands.add_parser("plan")
    plan_cmd.add_argument("archive")
    plan_cmd.add_argument("plan")
    plan_cmd.add_argument("--session", required=True)
    plan_cmd.add_argument("--account-id", required=True)
    plan_cmd.add_argument("--mapping")
    plan_cmd.add_argument("--fallback-date")
    for name in ("apply", "verify"):
        command = commands.add_parser(name)
        command.add_argument("archive")
        command.add_argument("plan")
        command.add_argument("journal")
    for command in (plan_cmd, *[commands.choices[k] for k in ("apply", "verify")]):
        command.add_argument("--credentials", required=True)
        command.add_argument("--allow-loopback-http", action="store_true")
    args = parser.parse_args()
    started = time.monotonic()
    try:
        if args.command == "plan":
            client = Client(
                args.session,
                args.credentials,
                args.account_id,
                allow_loopback_http=args.allow_loopback_http,
            )
            output = make_plan(
                args.archive, client, args.plan, args.mapping, args.fallback_date
            )
        else:
            plan = read_plan(args.plan)
            source = inventory(args.archive)
            if archive.digest(json_bytes(source)) != plan["inventory_sha256"]:
                raise TransferError("archive_changed")
            validate_plan(plan, source)
            client = Client(
                plan["session_url"],
                args.credentials,
                plan["account_id"],
                allow_loopback_http=args.allow_loopback_http,
            )
            output = execute(
                args.archive, plan, client, args.journal, args.command == "verify"
            )
        output.update(
            run=client.trace_id,
            duration_ms=round((time.monotonic() - started) * 1000),
            phases=client.events,
        )
        print(json.dumps(output, indent=2))
        return 0 if output.get("ok", True) else 2
    except (ValueError, OSError, sqlite3.Error, KeyError, TypeError) as exc:
        code = (
            str(exc)
            if isinstance(exc, ValueError) and re.fullmatch("[a-zA-Z0-9_]+", str(exc))
            else type(exc).__name__
        )
        print(json.dumps({"ok": False, "error": code}))
        return 1


if __name__ == "__main__":
    sys.exit(main())
