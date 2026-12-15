"""Stage a small, trusted mail export locally, then verify a fresh EML export."""

import argparse
import hashlib
import json
import os
import re
import sqlite3
import sys
import time
import uuid
from email import policy
from email.parser import BytesParser
from pathlib import Path

APPLICATION_ID = 0x524D4149
LIMIT = 32 * 1024 * 1024  # per message or metadata file


def digest(data: bytes) -> str:
    try:
        return hashlib.sha256(data).hexdigest()
    except TypeError:
        raise ValueError("integrity_error") from None


def key(*pieces) -> str:
    return digest(json.dumps(pieces, ensure_ascii=True, separators=(",", ":")).encode())


def read(p: Path) -> bytes:
    if p.is_symlink() or not p.is_file():
        raise ValueError("not_regular")
    with p.open("rb") as f:
        data = f.read(LIMIT + 1)
    if len(data) > LIMIT:
        raise ValueError("oversize")
    return data


def payload_v1(data, kind):
    try:
        d = json.loads(data)
    except (ValueError, UnicodeError, RecursionError):
        raise ValueError("invalid_json") from None
    if (
        type(d) != dict
        or type(d.get("Version")) != int
        or d["Version"] != 1
        or type(d.get("Payload")) != kind
    ):
        raise ValueError("unsupported_metadata")
    return d["Payload"]


def mboxrd_file(path: Path):
    """Stream a stationary mboxrd with a bounded buffer for each message."""
    if path.is_symlink() or not path.is_file():
        raise ValueError("not_regular")
    current = bytearray()
    seen = False
    at_start = True
    envelope_open = False
    envelope_has_text = False
    error = None
    with path.open("rb") as stream:
        while chunk := stream.readline(1024 * 1024):
            if at_start and chunk.startswith(b"From "):
                if seen:
                    yield (
                        (None, error)
                        if error
                        else (re.sub(rb"(?m)^>(>*From )", rb"\1", bytes(current)), None)
                    )
                current.clear()
                seen = True
                envelope_open = not chunk.endswith(b"\n")
                envelope_has_text = bool(chunk[5:].strip())
                error = (
                    None if envelope_open or envelope_has_text else "invalid_envelope"
                )
            else:
                if not seen:
                    raise ValueError("missing_envelope")
                if envelope_open:
                    # Envelope bytes are not message bytes. Consume an arbitrarily
                    # long envelope without buffering it or rejecting a partial line.
                    envelope_has_text = envelope_has_text or bool(chunk.strip())
                    envelope_open = not chunk.endswith(b"\n")
                    if not envelope_open and not envelope_has_text:
                        error = "invalid_envelope"
                elif not error:
                    if len(current) + len(chunk) > LIMIT:
                        error = "oversize"
                        current.clear()
                    else:
                        current.extend(chunk)
            # A partial line cannot introduce an envelope on the next chunk.
            at_start = chunk.endswith(b"\n")
    if not seen:
        raise ValueError("missing_envelope")
    if envelope_open:
        error = "invalid_envelope"
    yield (
        (None, error)
        if error
        else (re.sub(rb"(?m)^>(>*From )", rb"\1", bytes(current)), None)
    )


def validate_mime(raw: bytes) -> None:
    if not raw:
        raise ValueError("empty_message")
    try:
        m = BytesParser(policy=policy.default).parsebytes(raw)
        # Decoding discovers defects that the initial MIME parse cannot report.
        for part in m.walk():
            if not part.is_multipart():
                part.get_payload(decode=True)
            if part.defects:
                raise ValueError()
        if not m.keys():
            raise ValueError()
    except (ValueError, TypeError, RecursionError, IndexError, KeyError, UnicodeError):
        raise ValueError("malformed_mime") from None


def connect(db, write: bool) -> sqlite3.Connection:
    db = Path(db)
    if (
        db.is_symlink()
        or (db.exists() and not db.is_file())
        or (not write and not db.exists())
    ):
        raise ValueError("invalid_target")
    new = write and not db.exists()
    if new:
        os.close(os.open(db, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600))
    c = sqlite3.connect(
        db.resolve().as_uri() + ("?mode=rw" if write else "?mode=ro"), uri=True
    )
    try:
        c.execute("PRAGMA foreign_keys=ON")
        c.execute("PRAGMA trusted_schema=OFF")
        if new:
            c.executescript(f"""
            BEGIN IMMEDIATE;
            PRAGMA application_id={APPLICATION_ID};
            CREATE TABLE IF NOT EXISTS blob(h TEXT PRIMARY KEY, data BLOB NOT NULL);
            CREATE TABLE IF NOT EXISTS item(k TEXT PRIMARY KEY,h TEXT REFERENCES blob(h),
              meta BLOB NOT NULL,mh TEXT NOT NULL, catalog_id TEXT REFERENCES catalog(k));
            CREATE TABLE IF NOT EXISTS catalog(k TEXT PRIMARY KEY,labels BLOB NOT NULL,lh TEXT NOT NULL);
            COMMIT;
            """)
        elif c.execute("PRAGMA application_id").fetchone()[0] != APPLICATION_ID:
            raise ValueError("unknown_database")
        return c
    except Exception:
        c.close()
        if new:
            db.unlink(missing_ok=True)
        raise


def ingest(root, db, source, kind="eml"):
    root = Path(root)
    if (
        root.is_symlink()
        or not root.is_dir()
        or kind not in ("eml", "proton", "mboxrd")
        or not source.strip()
    ):
        raise ValueError("invalid_input")
    if Path(db).resolve().is_relative_to(root.resolve()):
        raise ValueError("database_inside_input")
    files = []

    def walk_error(_):
        raise ValueError("unreadable_directory")

    for base, dirs, names in os.walk(root, onerror=walk_error):
        if any((Path(base) / d).is_symlink() for d in dirs):
            raise ValueError("symlink_directory")
        for n in names:
            p = Path(base) / n
            if p.is_symlink() or not p.is_file():
                raise ValueError("not_regular")
            files.append(p)
    files.sort()

    c = connect(db, True)
    seen = set()
    stats = {"new": 0, "repeat": 0, "errors": [], "other_files": 0}

    def err(k, code):
        stats["errors"].append({"ref": k[:16], "reason": code})

    def add(k, raw, meta=b"", catalog_id=None):
        # Key identifies the source occurrence. Shared bytes do not imply a shared message.
        if k in seen:
            err(k, "duplicate_in_batch")
            return
        seen.add(k)
        h = digest(raw)
        with c:
            prev = c.execute(
                "SELECT h,meta,mh,catalog_id FROM item WHERE k=?", (k,)
            ).fetchone()
            if prev and prev != (h, meta, digest(meta), catalog_id):
                err(k, "source_conflict")
                return
            # An occurrence is immutable even when its replacement is not MIME.
            # Check that conflict before validating a new or repeated message.
            try:
                validate_mime(raw)
            except ValueError as e:
                err(k, str(e))
                return
            if not prev:
                c.execute("INSERT OR IGNORE INTO blob VALUES(?,?)", (h, raw))
                c.execute(
                    "INSERT INTO item VALUES(?,?,?,?,?)",
                    (k, h, meta, digest(meta), catalog_id),
                )
            row = c.execute(
                "SELECT data,meta FROM item JOIN blob USING(h) WHERE k=?", (k,)
            ).fetchone()
            if row != (raw, meta):
                raise ValueError("readback_failure")
        stats["repeat" if prev else "new"] += 1

    try:
        if kind == "proton":
            label_files = [p for p in files if p.name == "labels.json"]
            if len(label_files) != 1:
                raise ValueError("need_one_labels_json")
            labels = read(label_files[0])
            if any(
                not isinstance(obj, dict) or not isinstance(obj.get("ID"), str)
                for obj in payload_v1(labels, list)
            ):
                raise ValueError("invalid_labels")
            ck = key(source, kind)
            with c:
                c.execute(
                    "INSERT OR IGNORE INTO catalog VALUES(?,?,?)",
                    (ck, labels, digest(labels)),
                )
                if c.execute(
                    "SELECT labels,lh FROM catalog WHERE k=?", (ck,)
                ).fetchone() != (labels, digest(labels)):
                    raise ValueError("catalog_conflict")

        for p in files:
            rel = p.relative_to(root).as_posix()
            ref = key(source, kind, rel)
            try:
                if kind == "proton":
                    if p.name == "labels.json":
                        continue
                    if p.name.endswith(".metadata.json"):
                        if not p.with_name(
                            p.name.removesuffix(".metadata.json") + ".eml"
                        ).is_file():
                            orphan = payload_v1(read(p), dict)
                            if orphan.get("WriterType") in (1, 2):
                                err(ref, "fallback_or_unknown_writer")
                            else:
                                err(ref, "metadata_without_eml")
                        continue
                    if p.suffix != ".eml":
                        stats["other_files"] += 1
                        continue
                    mp = p.with_suffix(".metadata.json")
                    if not mp.is_file():
                        raise ValueError("missing_metadata")
                    meta = read(mp)
                    d = payload_v1(meta, dict)
                    if type(d.get("WriterType")) != int or d["WriterType"] != 0:
                        raise ValueError("fallback_or_unknown_writer")
                    if not d.get("ID") or d["ID"] != p.stem:
                        raise ValueError("metadata_id_mismatch")
                    if not isinstance(d.get("LabelIDs", []), list) or not all(
                        type(i) == str for i in d.get("LabelIDs", [])
                    ):
                        raise ValueError("invalid_label_ids")
                    add(key(source, kind, d["ID"]), read(p), meta, ck)
                elif kind == "eml" and p.suffix.lower() == ".eml":
                    add(ref, read(p))
                elif kind == "mboxrd" and p.suffix.lower() in (".mbox", ".mboxrd"):
                    for i, (raw, error) in enumerate(mboxrd_file(p)):
                        occurrence = key(source, kind, rel, i)
                        if error:
                            err(occurrence, error)
                        else:
                            add(occurrence, raw)
                else:
                    stats["other_files"] += 1
            except ValueError as e:
                err(ref, str(e))
            except OSError:
                err(ref, "read_error")

        if not stats["new"] and not stats["repeat"] and not stats["errors"]:
            err(key(source, kind), "no_messages")
        stats["ok"] = not stats["errors"] and stats["other_files"] == 0
        return stats
    finally:
        c.close()


def export(db, out):
    out = Path(out)
    c = connect(db, False)
    rows = []
    try:
        # Both passes must describe one snapshot, even during a concurrent import.
        c.execute("BEGIN")
        if c.execute("PRAGMA foreign_key_check").fetchone() is not None:
            raise ValueError("integrity_error")
        out.mkdir(mode=0o700, exist_ok=False)

        def emit(name, raw, h):
            if digest(raw) != h:
                raise ValueError("integrity_error")
            with (out / name).open("xb") as f:
                f.write(raw)
            if digest(read(out / name)) != h:
                raise ValueError("export_mismatch")
            rows.append({"file": name, "sha256": h})

        count = 0
        for k, h, data, meta, mh, ck in c.execute(
            "SELECT k,h,data,meta,mh,catalog_id FROM item LEFT JOIN blob USING(h) ORDER BY k"
        ):
            if (
                not isinstance(k, str)
                or not re.fullmatch("[0-9a-f]{64}", k)
                or data is None
                or digest(meta) != mh
            ):
                raise ValueError("integrity_error")
            emit(k + ".eml", data, h)
            if meta:
                if not isinstance(ck, str) or not re.fullmatch("[0-9a-f]{64}", ck):
                    raise ValueError("integrity_error")
                emit(k + ".metadata.json", meta, mh)
                rows[-1]["catalog"] = ck + ".labels.json"
            count += 1
        for k, labels, h in c.execute("SELECT k,labels,lh FROM catalog ORDER BY k"):
            if not isinstance(k, str) or not re.fullmatch("[0-9a-f]{64}", k):
                raise ValueError("integrity_error")
            emit(k + ".labels.json", labels, h)
        pending = out / "manifest.partial"
        with pending.open("x", encoding="utf-8") as f:
            json.dump(rows, f, indent=2)
        pending.rename(out / "manifest.json")
        return {"exported": count, "files_checked": len(rows)}
    finally:
        c.close()


if __name__ == "__main__":
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    i = sub.add_parser("ingest")
    i.add_argument("kind", choices=["eml", "proton", "mboxrd"])
    i.add_argument("source", help="stable synthetic source tag")
    i.add_argument("input_dir")
    i.add_argument("db")
    x = sub.add_parser("export")
    x.add_argument("db")
    x.add_argument("new_dir")
    args = parser.parse_args()
    started = time.monotonic()
    run = uuid.uuid4().hex
    try:
        r = (
            ingest(args.input_dir, args.db, args.source, args.kind)
            if args.action == "ingest"
            else export(args.db, args.new_dir)
        )
        r.update(run=run, duration_ms=round((time.monotonic() - started) * 1000))
        print(json.dumps(r, indent=2))
        sys.exit(0 if r.get("ok", True) else 2)
    except (ValueError, OSError, sqlite3.Error) as e:
        print(
            json.dumps(
                {
                    "run": run,
                    "ok": False,
                    "error": str(e)
                    if isinstance(e, ValueError) and re.fullmatch("[a-z_]+", str(e))
                    else type(e).__name__,
                }
            )
        )
        sys.exit(1)
