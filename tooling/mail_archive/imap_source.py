"""Copy an explicit IMAP UID snapshot to a private EML spool, without writes."""

import argparse
import base64
import fcntl
import hashlib
import imaplib
import ipaddress
import json
import os
import re
import sqlite3
import ssl
import stat
import sys
import tempfile
from contextlib import suppress
from datetime import UTC, datetime, timedelta, timezone
from pathlib import Path

try:
    from . import archive
    from .jmap_client import TransferError, normalize_keywords
except ImportError:
    import archive
    from jmap_client import TransferError, normalize_keywords


CHUNK = 1024 * 1024
PROGRESS_ID = 0x52494D50
MAX_JSON = 128 * 1024 * 1024
# The import API stores at most this many folder cursors with a job.
MAX_CURSORS = 1000
FLAGS = {
    "\\seen": "$seen",
    "\\answered": "$answered",
    "\\flagged": "$flagged",
    "\\draft": "$draft",
}
# Provider presets select only the public IMAP endpoint; credentials stay private.
PROVIDERS = {
    "imap": None,
    "gmail": ("imap.gmail.com", 993),
    "outlook": ("outlook.office365.com", 993),
}
# RFC 6154 roles that have a fixed destination folder. All Mail and Flagged are
# virtual views of mail stored elsewhere; snapshotting them duplicates messages.
ROLE_TARGETS = {"\\sent": "Sent", "\\drafts": "Drafts", "\\archive": "Archive"}
VIRTUAL_FOLDERS = {"\\all", "\\flagged"}
# Gmail system labels. None means the label has no folder of its own: Starred is
# the \Flagged keyword and Important is a provider ranking signal.
GMAIL_SYSTEM_LABELS = {
    "\\inbox": "Inbox",
    "\\sent": "Sent",
    "\\draft": "Drafts",
    "\\drafts": "Drafts",
    "\\important": None,
    "\\starred": None,
}
GMAIL_ARCHIVE = "Archive"
GMAIL_ATOM = re.compile(rb'[^\x00-\x20()"\\{%*\x7f]+')
GMAIL_SYSTEM = re.compile(rb"\\[A-Za-z]+")
MONTHS = {
    name: n + 1
    for n, name in enumerate(
        (
            "Jan",
            "Feb",
            "Mar",
            "Apr",
            "May",
            "Jun",
            "Jul",
            "Aug",
            "Sep",
            "Oct",
            "Nov",
            "Dec",
        )
    )
}


class SourceError(ValueError):
    """A fixed, content-free reason suitable for a progress report."""


def private_file(path, flags=os.O_RDONLY):
    """Reject symlinks and group/world-readable credentials or state files."""
    fd = os.open(path, flags | os.O_NOFOLLOW | os.O_NONBLOCK)
    info = os.fstat(fd)
    if (
        not stat.S_ISREG(info.st_mode)
        or info.st_mode & 0o077
        or info.st_uid != os.getuid()
    ):
        os.close(fd)
        raise SourceError("private_regular_file_required")
    return fd


def load_json(path, limit=MAX_JSON):
    with os.fdopen(private_file(path), "rb") as stream:
        raw = stream.read(limit + 1)
    if len(raw) > limit:
        raise SourceError("state_too_large")
    try:
        return json.loads(raw)
    except (ValueError, UnicodeError, RecursionError):
        raise SourceError("invalid_json") from None


def atomic_json(path, value):
    fd, temporary = tempfile.mkstemp(prefix="pending-", dir=path.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as stream:
            json.dump(value, stream, ensure_ascii=True, separators=(",", ":"))
            stream.write("\n")
            stream.flush()
            os.fsync(stream.fileno())
        if path.is_symlink():
            raise SourceError("invalid_state_path")
        os.replace(temporary, path)
        sync_directory(path.parent)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def sync_directory(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def private_directory(path):
    if not path.exists():
        path.mkdir(mode=0o700)
    info = path.lstat()
    if (
        not stat.S_ISDIR(info.st_mode)
        or info.st_mode & 0o077
        or info.st_uid != os.getuid()
    ):
        raise SourceError("private_directory_required")


def credentials(path):
    value = load_json(path, 64 * 1024)
    if type(value) is not dict or set(value) not in (
        {"username", "password"},
        {"username", "bearer"},
    ):
        raise SourceError("invalid_credentials")
    for text in value.values():
        if (
            not isinstance(text, str)
            or not text
            or any(c in text for c in "\x00\x01\r\n")
        ):
            raise SourceError("invalid_credentials")
    return value


def mailbox_argument(name):
    """Quoted IMAP modified UTF-7; names are data, never command fragments."""
    if (
        not isinstance(name, str)
        or not name
        or len(name) > 1024
        or any(ord(c) < 32 or ord(c) == 127 for c in name)
    ):
        raise SourceError("invalid_mailbox_name")
    output, pending = [], []

    def flush():
        if pending:
            encoded = base64.b64encode("".join(pending).encode("utf-16-be")).decode(
                "ascii"
            )
            output.append("&" + encoded.rstrip("=").replace("/", ",") + "-")
            pending.clear()

    for char in name:
        if 0x20 <= ord(char) <= 0x7E:
            flush()
            output.append("&-" if char == "&" else char)
        else:
            pending.append(char)
    flush()
    return '"' + "".join(output).replace("\\", "\\\\").replace('"', '\\"') + '"'


def is_inbox(name):
    """RFC 3501 section 5.1 reserves only 5-octet ASCII case variants of INBOX."""
    return name.isascii() and name.upper() == "INBOX"


def decode_mailbox(raw):
    try:
        text = raw.decode("ascii")
        output = []
        while text:
            before, marker, remainder = text.partition("&")
            output.append(before)
            if not marker:
                break
            encoded, end, text = remainder.partition("-")
            if not end:
                raise ValueError()
            if not encoded:
                output.append("&")
            else:
                if not re.fullmatch(r"[A-Za-z0-9+,]+", encoded):
                    raise ValueError()
                payload = encoded.replace(",", "/") + "=" * (-len(encoded) % 4)
                output.append(
                    base64.b64decode(payload, validate=True).decode("utf-16-be")
                )
        result = "".join(output)
        mailbox_argument(result)
        return "INBOX" if is_inbox(result) else result
    except (ValueError, UnicodeError):
        raise SourceError("unsupported_list_encoding") from None


def list_token(raw):
    """Parse an atom or a quoted string, retaining the unconsumed suffix."""
    raw = raw.lstrip(b" ")
    if not raw:
        raise SourceError("unsupported_list_response")
    if raw.startswith(b'"'):
        result = bytearray()
        n = 1
        while n < len(raw):
            char = raw[n]
            if char == 34:
                return bytes(result), raw[n + 1 :], True
            if char == 92:
                n += 1
                if n == len(raw) or raw[n] not in (34, 92):
                    raise SourceError("unsupported_list_response")
                char = raw[n]
            if char < 32 or char == 127:
                raise SourceError("unsupported_list_response")
            result.append(char)
            n += 1
        raise SourceError("unsupported_list_response")
    atom, separator, tail = raw.partition(b" ")
    if not atom or any(char < 33 or char > 126 or char in b'(){%*"\\' for char in atom):
        raise SourceError("unsupported_list_response")
    return atom, tail if separator else b"", False


def discover_folders(client, folder_map=None, inventory_only=False):
    """LIST all selectable folders; fail rather than guess at unknown syntax.

    Virtual All Mail and Flagged views are recorded but not selected unless
    explicitly mapped. Sent, Drafts and Archive roles get their fixed names.
    """
    folder_map = folder_map or {}
    if type(folder_map) is not dict:
        raise SourceError("invalid_folder_mapping")
    status, rows = client.list('""', '"*"')
    if status != "OK" or not isinstance(rows, list):
        raise SourceError("folder_discovery_failed")
    selected, inventory, seen = [], [], set()
    literal_tail = False
    for row in rows:
        if row is None and len(rows) == 1:
            continue
        if literal_tail and row == b"":
            literal_tail = False
            continue
        literal_tail = False
        literal = None
        if (
            isinstance(row, tuple)
            and len(row) == 2
            and all(isinstance(part, bytes) for part in row)
        ):
            raw, literal = row
            literal_tail = True
        elif isinstance(row, bytes):
            raw = row
        else:
            raise SourceError("unsupported_list_response")
        match = re.match(rb"^\(([^()]*)\) +", raw)
        if match is None:
            raise SourceError("unsupported_list_response")
        try:
            flags = [flag.decode("ascii") for flag in match[1].split()]
        except UnicodeError:
            raise SourceError("unsupported_list_response") from None
        delimiter, tail, quoted = list_token(raw[match.end() :])
        if not quoted and delimiter.upper() == b"NIL":
            delimiter = None
        elif not quoted or len(delimiter) != 1 or delimiter[0] > 126:
            raise SourceError("unsupported_list_delimiter")
        else:
            delimiter = delimiter.decode("ascii")
        if literal is not None:
            marker = re.fullmatch(rb" *\{(\d+)\}", tail)
            if marker is None or len(literal) != int(marker[1]):
                raise SourceError("unsupported_list_response")
            name = decode_mailbox(literal)
        else:
            name_bytes, rest, _ = list_token(tail)
            if rest.strip():
                raise SourceError("unsupported_list_response")
            name = decode_mailbox(name_bytes)
        if name in seen:
            raise SourceError("duplicate_list_mailbox")
        seen.add(name)
        selectable = "\\noselect" not in {flag.lower() for flag in flags}
        inventory.append(
            {
                "name": name,
                "delimiter": delimiter,
                "flags": flags,
                "selectable": selectable,
            }
        )
        if not selectable or inventory_only:
            continue
        roles = {flag.lower() for flag in flags}
        if name in folder_map:
            targets = folder_map[name]
        elif roles & VIRTUAL_FOLDERS:
            continue
        elif role := next((r for r in sorted(roles) if r in ROLE_TARGETS), None):
            targets = [ROLE_TARGETS[role]]
        else:
            parts = name.split(delimiter) if delimiter is not None else [name]
            if any(not part or part in (".", "..") or "/" in part for part in parts):
                raise SourceError("folder_mapping_required")
            targets = ["/".join(parts)]
        selected.append((name, targets))
    if not selected and not inventory_only:
        raise SourceError("no_selectable_mailboxes")
    if set(folder_map) - {name for name, _ in selected}:
        raise SourceError("invalid_folder_mapping")
    return sorted(selected), sorted(inventory, key=lambda item: item["name"])


def gmail_all_mail(inventory):
    """The one selectable folder carrying RFC 6154 \\All holds each message once."""
    names = [
        item["name"]
        for item in inventory
        if item["selectable"] and "\\all" in {f.lower() for f in item["flags"]}
    ]
    if len(names) != 1:
        raise SourceError("gmail_all_mail_unavailable")
    return names[0]


def require_gmail_extension(client):
    status, rows = client.capability()
    if status != "OK" or not rows or not isinstance(rows[0], bytes):
        raise SourceError("gmail_extension_unavailable")
    if b"X-GM-EXT-1" not in rows[0].upper().split():
        raise SourceError("gmail_extension_unavailable")


def gmail_label_argument(label):
    """A search argument for one Gmail label: a system atom or a quoted name."""
    if isinstance(label, str) and label.startswith("\\"):
        if not GMAIL_SYSTEM.fullmatch(label.encode("ascii", "replace")):
            raise SourceError("invalid_gmail_label")
        if label.lower() not in GMAIL_SYSTEM_LABELS:
            raise SourceError("unsupported_gmail_label")
        return label
    try:
        return mailbox_argument(label)
    except SourceError:
        raise SourceError("invalid_gmail_label") from None


def gmail_labels(row):
    """Split X-GM-LABELS from one FETCH row, returning (labels, remaining row).

    Labels are atoms, quoted strings or backslash system names. A literal label
    or unbalanced list is rejected instead of being skipped.
    """
    match = re.search(rb"\bX-GM-LABELS \(", row, re.IGNORECASE)
    if match is None:
        return None, row
    n, labels = match.end(), []
    while True:
        while n < len(row) and row[n] == 32:
            n += 1
        if n >= len(row):
            raise SourceError("unsupported_gmail_labels")
        if row[n] == 41:
            return labels, row[: match.start()] + row[n + 1 :]
        if row[n] == 92:
            token = GMAIL_SYSTEM.match(row, n)
            if token is None:
                raise SourceError("unsupported_gmail_labels")
            labels.append(token[0].decode("ascii"))
            n = token.end()
        elif row[n] == 34:
            value, rest, _ = list_token(row[n:])
            labels.append(gmail_label_name(value))
            n = len(row) - len(rest)
        else:
            token = GMAIL_ATOM.match(row, n)
            if token is None:
                raise SourceError("unsupported_gmail_labels")
            labels.append(gmail_label_name(token[0]))
            n = token.end()


def join_literals(rows):
    """Rejoin imaplib's (prefix, literal) tuples into one quoted response row.

    The element after a literal continues the same response. A literal becomes
    an escaped quoted string so label parsing sees one bounded token.
    """
    joined, current = [], None
    for row in rows:
        if isinstance(row, tuple):
            if len(row) != 2 or not all(isinstance(part, bytes) for part in row):
                raise SourceError("invalid_fetch_metadata")
            head, literal = row
            marker = re.search(rb"\{(\d+)\}$", head)
            if marker is None or int(marker[1]) != len(literal):
                raise SourceError("invalid_fetch_metadata")
            if any(byte < 32 or byte == 127 for byte in literal):
                raise SourceError("unsupported_gmail_labels")
            quoted = b'"' + literal.replace(b"\\", b"\\\\").replace(b'"', b'\\"') + b'"'
            current = (current or b"") + head[: marker.start()] + quoted
        elif isinstance(row, bytes) and current is not None:
            joined.append(current + row)
            current = None
        else:
            joined.append(row)
    if current is not None:
        joined.append(current)
    return joined


def valid_gmail_id(value):
    return (
        isinstance(value, str)
        and value.isascii()
        and value.isdigit()
        and 0 < int(value) < 2**64
    )


def fetch_gmail_ids(client, uids):
    """Freeze X-GM-MSGID for a UID snapshot in one read-only FETCH."""
    if not uids:
        return {}
    status, rows = client.uid("FETCH", "1:*", "(UID X-GM-MSGID)")
    if status != "OK" or not isinstance(rows, list):
        raise SourceError("metadata_fetch_failed")
    wanted, found = set(uids), {}
    for row in rows:
        if not isinstance(row, bytes):
            continue
        uid = re.findall(rb"\bUID (\d+)\b", row, re.IGNORECASE)
        msgid = re.findall(rb"\bX-GM-MSGID (\d+)\b", row, re.IGNORECASE)
        # Unsolicited flag updates for a selected UID carry no message ID.
        if len(uid) != 1 or int(uid[0]) not in wanted or not msgid:
            continue
        value = msgid[0].decode("ascii")
        if len(msgid) != 1 or not valid_gmail_id(value) or int(uid[0]) in found:
            raise SourceError("gmail_metadata_missing")
        found[int(uid[0])] = value
    if set(found) != wanted:
        raise SourceError("gmail_metadata_missing")
    if len(set(found.values())) != len(found):
        raise SourceError("duplicate_gmail_message")
    return {str(uid): found[uid] for uid in uids}


def gmail_label_name(raw):
    try:
        return decode_mailbox(raw)
    except SourceError:
        raise SourceError("unsupported_gmail_labels") from None


def gmail_destinations(labels, label_map):
    """One Gmail message keeps every label as a destination folder.

    A message whose only labels have no folder stays in the archive, matching
    Gmail's All Mail without Inbox.
    """
    targets = set()
    for label in labels:
        if label.startswith("\\"):
            lowered = label.lower()
            if lowered not in GMAIL_SYSTEM_LABELS:
                raise SourceError("unsupported_gmail_label")
            names = [GMAIL_SYSTEM_LABELS[lowered]] if GMAIL_SYSTEM_LABELS[lowered] else []
        else:
            names = label_map.get(label, [label])
        for name in names:
            validate_destination_path(name)
            targets.add(name)
    return sorted(targets) or [GMAIL_ARCHIVE]


def source_identity(origin, source):
    """Opaque name of one account and source tag, shared by its snapshots."""
    return archive.key("import-source-v1", origin, source)


def load_since(path, source_key):
    """Read what `rox_import.py since` reported about earlier imports."""
    value = load_json(path)
    if type(value) is not dict or value.get("version") != 1:
        raise SourceError("invalid_since")
    if value.get("kind") != "rox_import_since" or type(value.get("sources")) is not dict:
        raise SourceError("invalid_since")
    cursors, known = value["sources"].get(source_key), value.get("known")
    if cursors is None:
        # Another tag or account names every occurrence differently, so
        # catching up from it would import the whole mailbox again.
        raise SourceError("source_not_imported_before")
    if (
        type(cursors) is not list
        or any(
            type(c) is not dict
            or not isinstance(c.get("folder"), str)
            or type(c.get("uid_validity")) is not int
            for c in cursors
        )
        or type(known) is not list
        or any(not isinstance(k, str) or not re.fullmatch("[0-9a-f]{64}", k) for k in known)
    ):
        raise SourceError("invalid_since")
    return {
        "validity": {c["folder"]: c["uid_validity"] for c in cursors},
        "known": sorted(set(known)),
    }


def folder_was_reset(client, origin, folders, since):
    """Compare every folder's UIDVALIDITY with the one last imported."""
    for name, _ in folders:
        previous = since["validity"].get(archive.key(origin, name))
        if previous is not None and select_snapshot(client, name)[0] != previous:
            return True
    return False


def skip_known(saved, known, occurrence_key):
    """Leave occurrences an earlier import already handled out of a snapshot."""
    skipped = [uid for uid in saved["uids"] if occurrence_key(uid) in known]
    if not skipped:
        return
    saved["skipped_uids"] = skipped
    saved["uids"] = sorted(set(saved["uids"]) - set(skipped))
    if "gmail_ids" in saved:
        saved["gmail_ids"] = {str(uid): saved["gmail_ids"][str(uid)] for uid in saved["uids"]}


def occurrence_ref(origin, name, saved, uid, gmail):
    """Opaque occurrence identity: X-GM-MSGID for Gmail, else folder and UID."""
    if gmail is not None:
        return archive.key(origin, "gmail", saved["gmail_ids"][str(uid)])
    return archive.key(origin, name, saved["uidvalidity"], uid)


def gmail_progress_mailboxes(entry, gmail):
    """Recompute a saved Gmail entry's folders from its immutable labels."""
    msgid, labels = entry.get("gmail_msgid"), entry.get("gmail_labels")
    if (
        gmail is None
        or not valid_gmail_id(msgid)
        or type(labels) is not list
        or any(not isinstance(label, str) for label in labels)
    ):
        raise SourceError("invalid_progress_record")
    try:
        return gmail_destinations(labels, gmail["label_map"])
    except SourceError:
        raise SourceError("invalid_progress_record") from None


def validate_gmail_options(gmail):
    """Normalize {"labels": [names] | None, "label_map": {label: [paths]}}."""
    if type(gmail) is not dict or set(gmail) - {"labels", "label_map"}:
        raise SourceError("invalid_snapshot_options")
    labels = gmail.get("labels")
    if labels is not None:
        if type(labels) is not list or not labels or len(set(labels)) != len(labels):
            raise SourceError("invalid_gmail_label")
        for label in labels:
            gmail_label_argument(label)
        labels = sorted(labels)
    label_map = gmail.get("label_map") or {}
    if type(label_map) is not dict:
        raise SourceError("invalid_folder_mapping")
    for label, targets in label_map.items():
        if (
            label.startswith("\\")
            or type(targets) is not list
            or not targets
            or any(not isinstance(target, str) for target in targets)
            or len(set(targets)) != len(targets)
        ):
            raise SourceError("invalid_folder_mapping")
        for target in targets:
            validate_destination_path(target)
    return {"labels": labels, "label_map": label_map}


def internal_date(value):
    match = re.fullmatch(
        r" ?(\d{1,2})-([A-Za-z]{3})-(\d{4}) (\d{2}):(\d{2}):(\d{2}) ([+-])(\d{2})(\d{2})",
        value,
    )
    if not match:
        raise SourceError("invalid_internal_date")
    day, month, year, hour, minute, second, sign, zh, zm = match.groups()
    try:
        if int(zh) > 23 or int(zm) > 59:
            raise ValueError()
        offset = timedelta(hours=int(zh), minutes=int(zm)) * (1 if sign == "+" else -1)
        stamp = datetime(
            int(year),
            MONTHS[month.title()],
            int(day),
            int(hour),
            int(minute),
            int(second),
            tzinfo=timezone(offset),
        )
        return (
            stamp.astimezone(UTC).isoformat(timespec="seconds").replace("+00:00", "Z")
        )
    except (ValueError, KeyError, OverflowError):
        raise SourceError("invalid_internal_date") from None


def validate_keyword_map(value):
    if value is None:
        return {}
    if type(value) is not dict:
        raise SourceError("invalid_keyword_map")
    result = {}
    for source_flag, target in value.items():
        if (
            not isinstance(source_flag, str)
            or not source_flag
            or len(source_flag) > 255
        ):
            raise SourceError("invalid_keyword_map")
        atom = source_flag.removeprefix("\\")
        if not atom or any(
            ord(c) < 33 or ord(c) > 126 or c in '(){]%*"\\' for c in atom
        ):
            raise SourceError("invalid_keyword_map")
        source_flag = source_flag.lower()
        if source_flag in result or source_flag == "\\recent":
            raise SourceError("invalid_keyword_map")
        try:
            normalized = next(iter(normalize_keywords({target: True})))
        except (TransferError, TypeError, StopIteration):
            raise SourceError("invalid_keyword_map") from None
        if normalized in ("$recent", "$deleted") or (
            source_flag in FLAGS and normalized != FLAGS[source_flag]
        ):
            raise SourceError("invalid_keyword_map")
        result[source_flag] = normalized
    return result


def keyword_mapping(flags, explicit=None):
    keywords, omitted = {}, []
    mapping = {**FLAGS, **(explicit or {})}
    for flag in flags:
        normalized = flag.lower()
        if normalized in mapping:
            keywords[mapping[normalized]] = True
        elif normalized != "\\recent":
            omitted.append(flag)
    return keywords, omitted


class LiteralLimit:
    # imaplib otherwise trusts the server's announced literal length before
    # returning it to the caller. A partial BODY request needs at most CHUNK+1.
    def read(self, size):
        if size > CHUNK + 1:
            raise SourceError("literal_limit_exceeded")
        return super().read(size)


class BoundedIMAP(LiteralLimit, imaplib.IMAP4):
    pass


class BoundedIMAPSSL(LiteralLimit, imaplib.IMAP4_SSL):
    pass


def connect(host, port, auth, plain_loopback=False, ca_file=None, timeout=30):
    if plain_loopback:
        try:
            if not ipaddress.ip_address(host).is_loopback or ca_file:
                raise ValueError()
        except ValueError:
            raise SourceError("plaintext_requires_numeric_loopback") from None
        client = BoundedIMAP(host, port, timeout=timeout)
    else:
        context = ssl.create_default_context(cafile=ca_file)
        client = BoundedIMAPSSL(host, port, ssl_context=context, timeout=timeout)
    client.debug = 0
    try:
        if "password" in auth:
            # imaplib.login quotes the password but passes the username verbatim.
            status, _ = client.login(client._quote(auth["username"]), auth["password"])
        else:
            initial = f"user={auth['username']}\x01auth=Bearer {auth['bearer']}\x01\x01".encode()
            responses = iter((initial, b""))
            status, _ = client.authenticate("XOAUTH2", lambda _: next(responses, b""))
        if status != "OK":
            raise SourceError("authentication_failed")
        return client
    except (OSError, ValueError, imaplib.IMAP4.error):
        with suppress(OSError, imaplib.IMAP4.error, SourceError):
            client.logout()
        with suppress(OSError, AttributeError):
            client.shutdown()
        raise SourceError("authentication_failed") from None


def select_snapshot(client, name, gmail_labels_selected=None):
    status, _ = client.select(mailbox_argument(name), readonly=True)
    if status != "OK":
        raise SourceError("mailbox_unavailable")
    _, values = client.response("UIDVALIDITY")
    if (
        not values
        or len(values) != 1
        or not isinstance(values[0], bytes)
        or not values[0].isdigit()
    ):
        raise SourceError("uidvalidity_missing")
    validity = int(values[0])
    if not 0 < validity < 2**32:
        raise SourceError("invalid_uidvalidity")
    # A Gmail label selection is the union of label searches inside All Mail,
    # so a message carrying several selected labels is still one UID.
    criteria = (
        [("ALL",)]
        if gmail_labels_selected is None
        else [("X-GM-LABELS", gmail_label_argument(label)) for label in gmail_labels_selected]
    )
    uids = set()
    for criterion in criteria:
        status, rows = client.uid("SEARCH", None, *criterion)
        if (
            status != "OK"
            or not isinstance(rows, list)
            or any(not isinstance(row, bytes) for row in rows)
        ):
            raise SourceError("search_failed")
        tokens = b" ".join(rows).split()
        if any(not token.isdigit() or not 0 < int(token) < 2**32 for token in tokens):
            raise SourceError("invalid_uid_list")
        found = [int(token) for token in tokens]
        if len(found) != len(set(found)):
            raise SourceError("invalid_uid_list")
        uids.update(found)
    return validity, sorted(uids)


def fetch_metadata(client, uid):
    size, flags, stamp, _ = _fetch_metadata(
        client, uid, "(UID FLAGS INTERNALDATE RFC822.SIZE)", gmail=False
    )
    return size, flags, stamp


def fetch_gmail_metadata(client, uid):
    """Return (size, flags, INTERNALDATE, X-GM-MSGID, X-GM-LABELS) for one UID."""
    size, flags, stamp, extension = _fetch_metadata(
        client,
        uid,
        "(UID FLAGS INTERNALDATE RFC822.SIZE X-GM-MSGID X-GM-LABELS)",
        gmail=True,
    )
    return size, flags, stamp, *extension


def _fetch_metadata(client, uid, query, gmail):
    status, rows = client.uid("FETCH", str(uid), query)
    if status != "OK":
        raise SourceError("metadata_fetch_failed")
    uid_bytes = str(uid).encode()
    matches = []
    for row in join_literals(rows) if gmail else rows:
        if not isinstance(row, bytes):
            continue
        # Quoted label names may contain any text; remove them before matching.
        labels, row = gmail_labels(row) if gmail else (None, row)
        without_flags = re.sub(
            rb"\bFLAGS \([^()]*\)", b"FLAGS ()", row, flags=re.IGNORECASE
        )
        if re.search(rb"\bUID " + uid_bytes + rb"\b", without_flags, re.IGNORECASE):
            matches.append((row, labels))
    if not matches:
        raise SourceError("source_uid_missing")
    if len(matches) != 1:
        raise SourceError("invalid_fetch_metadata")
    row, labels = matches[0]
    flag_matches = list(re.finditer(rb"\bFLAGS \(([^()]*)\)", row, re.IGNORECASE))
    if len(flag_matches) != 1:
        raise SourceError("invalid_fetch_metadata")
    flags = flag_matches[0]
    attrs = row[: flags.start()] + b" " + row[flags.end() :]
    uids = re.findall(rb"\bUID (\d+)\b", attrs, re.IGNORECASE)
    sizes = re.findall(rb"\bRFC822\.SIZE (\d+)\b", attrs, re.IGNORECASE)
    dates = re.findall(rb'\bINTERNALDATE "([^"]+)"', attrs, re.IGNORECASE)
    if uids != [uid_bytes] or len(sizes) != 1 or len(dates) != 1:
        raise SourceError("invalid_fetch_metadata")
    try:
        source_flags = [flag.decode("ascii") for flag in flags[1].split()]
        stamp = internal_date(dates[0].decode("ascii"))
    except UnicodeError:
        raise SourceError("invalid_fetch_metadata") from None
    extension = None
    if gmail:
        ids = re.findall(rb"\bX-GM-MSGID (\d+)\b", attrs, re.IGNORECASE)
        if labels is None or len(ids) != 1 or not valid_gmail_id(ids[0].decode("ascii")):
            raise SourceError("gmail_metadata_missing")
        extension = (ids[0].decode("ascii"), labels)
    return int(sizes[0]), source_flags, stamp, extension


def fetch_chunk(client, uid, offset, count):
    status, rows = client.uid("FETCH", str(uid), f"(UID BODY.PEEK[]<{offset}.{count}>)")
    if status != "OK":
        raise SourceError("body_fetch_failed")
    candidates = []
    for n, row in enumerate(rows):
        if (
            not isinstance(row, tuple)
            or len(row) != 2
            or not all(isinstance(x, bytes) for x in row)
        ):
            continue
        header, literal = row
        marker = re.search(rb"\bBODY\[\]<(\d+)>", header, re.IGNORECASE)
        if marker is None:
            continue
        # UID may follow the body literal; stop before another FETCH response.
        tails = []
        for tail in rows[n + 1 :]:
            if not isinstance(tail, bytes) or re.match(rb"\d+ \(", tail):
                break
            tails.append(tail)
        metadata = header + b" ".join(tails)
        identifiers = re.findall(rb"\bUID (\d+)\b", metadata, re.IGNORECASE)
        if (
            identifiers != [str(uid).encode()]
            or int(marker[1]) != offset
            or len(literal) > count
        ):
            raise SourceError("body_identity_mismatch")
        candidates.append(literal)
    if len(candidates) != 1:
        raise SourceError("source_body_missing")
    return candidates[0]


def copy_message(client, uid, size, destination, output):
    fd, temporary = tempfile.mkstemp(prefix="partial-", dir=output)
    temporary = Path(temporary)
    digest = hashlib.sha256()
    try:
        with os.fdopen(fd, "wb") as stream:
            offset = 0
            while offset < size:
                remaining = size - offset
                # Ask for one extra byte in the final chunk to detect a false
                # RFC822.SIZE, without allowing an unbounded server literal.
                count = CHUNK if remaining > CHUNK else remaining + 1
                chunk = fetch_chunk(client, uid, offset, count)
                if len(chunk) != min(CHUNK, remaining):
                    raise SourceError("body_size_mismatch")
                stream.write(chunk)
                digest.update(chunk)
                offset += len(chunk)
            stream.flush()
            os.fsync(stream.fileno())
        try:
            archive.validate_mime(archive.read(temporary))
        except ValueError:
            raise SourceError("malformed_mime") from None
        hexdigest = digest.hexdigest()
        if destination.exists() or destination.is_symlink():
            if not valid_file(destination, size, hexdigest):
                raise SourceError("source_conflict")
        else:
            # A complete file becomes visible before its durable progress row.
            # A crash between these operations is recovered by hash comparison.
            os.link(temporary, destination)
            sync_directory(destination.parent)
        return hexdigest
    finally:
        temporary.unlink(missing_ok=True)


def valid_file(path, size, digest):
    try:
        with os.fdopen(private_file(path), "rb") as stream:
            raw = stream.read(archive.LIMIT + 1)
        return len(raw) == size and archive.digest(raw) == digest
    except (OSError, SourceError):
        return False


def progress_database(path):
    fresh = not path.exists()
    if fresh:
        os.close(
            os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
        )
    else:
        os.close(private_file(path))
    database = sqlite3.connect(path)
    try:
        database.execute("PRAGMA trusted_schema=OFF")
        if fresh:
            database.executescript(f"""
                BEGIN IMMEDIATE;
                PRAGMA application_id={PROGRESS_ID};
                CREATE TABLE entries (k TEXT PRIMARY KEY, metadata TEXT NOT NULL);
                COMMIT;
            """)
        if database.execute("PRAGMA application_id").fetchone()[0] != PROGRESS_ID:
            raise SourceError("invalid_progress_database")
        return database
    except Exception:
        database.close()
        if fresh:
            path.unlink(missing_ok=True)
        raise


def validate_destination_path(name):
    """Match the destination path grammar enforced by transfer.metadata."""
    if not isinstance(name, str) or not name or any(ord(c) < 32 for c in name):
        raise SourceError("invalid_folder_mapping")
    try:
        invalid = any(
            not part or part in (".", "..") or len(part.encode()) > 200
            for part in name.split("/")
        )
    except UnicodeEncodeError:
        raise SourceError("invalid_folder_mapping") from None
    if invalid:
        raise SourceError("invalid_folder_mapping")


def capture(
    client,
    output,
    source,
    origin,
    folders,
    *,
    max_bytes=2 * 1024**3,
    max_messages=100000,
    keyword_map=None,
    folder_inventory=None,
    gmail=None,
    since=None,
):
    """Authenticated connection seam, also used by deterministic local tests.

    folders is [(source mailbox name, [destination mailbox names]), ...].
    With gmail options, folders is exactly [(All Mail name, None)]: each
    message is read once and its X-GM-LABELS become its destination folders.
    With since (from load_since), occurrences of earlier imports are skipped.
    The caller owns login/logout. Nothing in this function mutates IMAP state.
    """
    keyword_map = validate_keyword_map(keyword_map)
    if gmail is not None:
        gmail = validate_gmail_options(gmail)
        if len(folders) != 1 or folders[0][1] is not None:
            raise SourceError("invalid_snapshot_options")
    if not isinstance(source, str) or not source or len(source) > 256:
        raise SourceError("invalid_source_tag")
    if (
        not folders
        or len({name for name, _ in folders}) != len(folders)
        or max_bytes < 1
        or max_messages < 1
    ):
        raise SourceError("invalid_snapshot_options")
    normalized = []
    for name, targets in folders:
        mailbox_argument(name)
        if gmail is not None:
            normalized.append([name, None])
            continue
        if (
            not isinstance(targets, list)
            or not targets
            or any(not isinstance(target, str) for target in targets)
            or len(set(targets)) != len(targets)
        ):
            raise SourceError("invalid_folder_mapping")
        for target in targets:
            validate_destination_path(target)
        normalized.append(["INBOX" if is_inbox(name) else name, targets])
    if len({name for name, _ in normalized}) != len(normalized):
        raise SourceError("duplicate_source_mailbox")
    output = Path(output)
    private_directory(output)
    corpus = output / "eml"
    private_directory(corpus)
    lock_path = output / "source.lock"
    try:
        lock_fd = os.open(
            lock_path, os.O_RDWR | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600
        )
    except FileExistsError:
        lock_fd = private_file(lock_path, os.O_RDWR)
    with os.fdopen(lock_fd, "a+b") as lock:
        try:
            fcntl.flock(lock.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise SourceError("snapshot_in_use") from None
        return _capture(
            client,
            output,
            corpus,
            source,
            origin,
            normalized,
            max_bytes,
            max_messages,
            keyword_map,
            folder_inventory,
            gmail,
            since,
        )


def _capture(
    client,
    output,
    corpus,
    source,
    origin,
    folders,
    max_bytes,
    max_messages,
    keyword_map,
    folder_inventory,
    gmail,
    since,
):
    # Only tool-created temporary files in this owned directory are discarded.
    # They never appear in eml/, the progress database or an accepted manifest.
    for path in output.iterdir():
        if re.fullmatch(r"(?:pending|partial)-[a-z0-9_]{8}", path.name):
            os.close(private_file(path))
            path.unlink()
    checkpoint_path = output / "checkpoint.json"
    source_kind = "imap" if gmail is None else "gmail"
    config = {
        "version": 1,
        "source_kind": source_kind,
        "source_tag": source,
        "origin": origin,
        "folders": folders,
    }
    if gmail is not None:
        # Label folders may appear later without changing the All Mail scope.
        config["gmail"] = gmail
    elif folder_inventory is not None:
        config["discovered_hierarchy"] = {
            item["name"]: item["delimiter"]
            for item in folder_inventory
            if item["selectable"]
        }
    if since is not None:
        # A retry must skip exactly what the frozen snapshot skipped.
        config["since"] = archive.key(since)
    if checkpoint_path.exists() or checkpoint_path.is_symlink():
        checkpoint = load_json(checkpoint_path)
        if (
            type(checkpoint) is not dict
            or checkpoint.get("config") != config
            or type(checkpoint.get("snapshots")) is not dict
        ):
            raise SourceError("snapshot_configuration_changed")
    else:
        if any(corpus.iterdir()) or (output / "progress.db").exists():
            raise SourceError("snapshot_checkpoint_missing")
        checkpoint = {"config": config, "snapshots": {}}
        atomic_json(checkpoint_path, checkpoint)
    snapshots = checkpoint["snapshots"]
    if since is not None and type(checkpoint.get("reset")) is not bool:
        # Gmail message IDs survive a folder reset; folder UIDs do not.
        checkpoint["reset"] = gmail is None and folder_was_reset(
            client, origin, folders, since
        )
        atomic_json(checkpoint_path, checkpoint)
    reset = since is not None and checkpoint["reset"]
    known = set() if since is None or reset else set(since["known"])
    expected = {}
    for name, targets in folders:
        saved = snapshots.get(name)
        if saved is None:
            continue
        if (
            type(saved) is not dict
            or type(saved.get("uidvalidity")) is not int
            or not 0 < saved["uidvalidity"] < 2**32
            or type(saved.get("uids")) is not list
        ):
            raise SourceError("invalid_checkpoint")
        if any(
            type(uid) is not int or not 0 < uid < 2**32 for uid in saved["uids"]
        ) or saved["uids"] != sorted(set(saved["uids"])):
            raise SourceError("invalid_checkpoint")
        skipped = saved.get("skipped_uids", [])
        if type(skipped) is not list or any(type(uid) is not int for uid in skipped):
            raise SourceError("invalid_checkpoint")
        if gmail is not None:
            ids = saved.get("gmail_ids")
            if (
                type(ids) is not dict
                or list(ids) != [str(uid) for uid in saved["uids"]]
                or not all(valid_gmail_id(v) for v in ids.values())
                or len(set(ids.values())) != len(ids)
            ):
                raise SourceError("invalid_checkpoint")
        for uid in saved["uids"]:
            ref = occurrence_ref(origin, name, saved, uid, gmail)
            expected[ref + ".eml"] = targets
    if set(snapshots) - {name for name, _ in folders}:
        raise SourceError("invalid_checkpoint")
    storage_bytes = 0
    for path in corpus.iterdir():
        if path.name not in expected:
            raise SourceError("unexpected_spool_file")
        fd = private_file(path)
        storage_bytes += os.fstat(fd).st_size
        os.close(fd)
    database = progress_database(output / "progress.db")
    try:
        entries = {
            k: json.loads(metadata)
            for k, metadata in database.execute("SELECT k, metadata FROM entries")
        }
        for k, entry in entries.items():
            if type(entry) is not dict or not isinstance(entry.get("source_ref"), str):
                raise SourceError("invalid_progress_record")
            name = entry["source_ref"] + ".eml"
            if (
                name not in expected
                or k != archive.key(source, "eml", name)
                or entry.get("mailboxes")
                != (expected[name] or gmail_progress_mailboxes(entry, gmail))
                or (
                    gmail is not None
                    and entry["source_ref"] != archive.key(origin, "gmail", entry["gmail_msgid"])
                )
            ):
                raise SourceError("invalid_progress_record")
            if type(entry.get("source_flags")) is not list or any(
                not isinstance(flag, str) for flag in entry["source_flags"]
            ):
                raise SourceError("invalid_progress_record")
            if (
                type(entry.get("size")) is not int
                or not 0 < entry["size"] <= archive.LIMIT
                or not isinstance(entry.get("sha256"), str)
                or not re.fullmatch("[0-9a-f]{64}", entry["sha256"])
            ):
                raise SourceError("invalid_progress_record")
            if not isinstance(entry.get("receivedAt"), str) or not re.fullmatch(
                r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z", entry["receivedAt"]
            ):
                raise SourceError("invalid_progress_record")
            # The immutable source flags are authoritative. An explicit new map
            # can resolve an earlier omission without another body download.
            entry["keywords"] = keyword_mapping(entry["source_flags"], keyword_map)[0]
        manifest = {
            "version": 1,
            "source_kind": source_kind,
            "source_tag": source,
            "complete": False,
            "source_errors": [],
            "warnings": [],
            "keyword_map": keyword_map,
            "entries": entries,
        }
        if folder_inventory is not None:
            manifest["folder_inventory"] = folder_inventory
        # Readers must never see a successful manifest while work is running.
        manifest["source_errors"] = [
            {"ref": archive.key(origin), "reason": "snapshot_in_progress"}
        ]
        atomic_json(output / ".source.json", manifest)
        errors, warnings = [], []
        copied = repeated = 0
        folders_to_read = folders
        if sum(len(saved["uids"]) for saved in snapshots.values()) > max_messages:
            errors.append(
                {"ref": archive.key(origin), "reason": "message_limit_exceeded"}
            )
            folders_to_read = []
        for name, targets in folders_to_read:
            folder_ref = archive.key(origin, name)
            try:
                validity, current_uids = select_snapshot(
                    client, name, gmail["labels"] if gmail is not None else None
                )
                saved = snapshots.get(name)
                if saved is None:
                    saved = {"uidvalidity": validity, "uids": current_uids}
                    if gmail is not None:
                        # X-GM-MSGID, not the folder UID, names each occurrence,
                        # so later snapshots of one account share its identity.
                        saved["gmail_ids"] = fetch_gmail_ids(client, current_uids)
                    skip_known(
                        saved,
                        known,
                        lambda uid: archive.key(
                            source,
                            "eml",
                            occurrence_ref(origin, name, saved, uid, gmail) + ".eml",
                        ),
                    )
                    if (
                        sum(len(s["uids"]) for s in snapshots.values())
                        + len(saved["uids"])
                        > max_messages
                    ):
                        raise SourceError("message_limit_exceeded")
                    snapshots[name] = saved
                    atomic_json(checkpoint_path, checkpoint)
                elif saved["uidvalidity"] != validity:
                    raise SourceError("uidvalidity_changed")
                added = len(
                    set(current_uids) - set(saved["uids"]) - set(saved.get("skipped_uids", []))
                )
                if added:
                    warnings.append(
                        {
                            "ref": folder_ref,
                            "reason": "arrivals_outside_snapshot",
                            "count": added,
                        }
                    )
                for uid in saved["uids"]:
                    ref = occurrence_ref(origin, name, saved, uid, gmail)
                    filename = ref + ".eml"
                    k = archive.key(source, "eml", filename)
                    destination = corpus / filename
                    try:
                        entry = entries.get(k)
                        if entry is not None:
                            if not valid_file(
                                destination, entry["size"], entry["sha256"]
                            ):
                                raise SourceError("spool_integrity_error")
                            repeated += 1
                        else:
                            extension = {}
                            if gmail is None:
                                size, source_flags, received = fetch_metadata(client, uid)
                                mailboxes = targets
                            else:
                                size, source_flags, received, msgid, labels = (
                                    fetch_gmail_metadata(client, uid)
                                )
                                if msgid != saved["gmail_ids"][str(uid)]:
                                    raise SourceError("gmail_identity_changed")
                                mailboxes = gmail_destinations(labels, gmail["label_map"])
                                extension = {"gmail_msgid": msgid, "gmail_labels": labels}
                            if not 0 < size <= archive.LIMIT:
                                raise SourceError("message_size_limit_exceeded")
                            old_size = (
                                destination.stat().st_size
                                if destination.exists()
                                else 0
                            )
                            if storage_bytes + max(0, size - old_size) > max_bytes:
                                raise SourceError("spool_size_limit_exceeded")
                            digest = copy_message(
                                client, uid, size, destination, output
                            )
                            storage_bytes += max(0, destination.stat().st_size - old_size)
                            keywords, _ = keyword_mapping(source_flags, keyword_map)
                            entry = {
                                "mailboxes": mailboxes,
                                "keywords": keywords,
                                "receivedAt": received,
                                "sha256": digest,
                                "size": size,
                                "source_flags": source_flags,
                                "source_ref": ref,
                                **extension,
                            }
                            with database:
                                database.execute(
                                    "INSERT INTO entries(k, metadata) VALUES (?, ?)",
                                    (
                                        k,
                                        json.dumps(
                                            entry, ensure_ascii=True, separators=(",", ":")
                                        ),
                                    ),
                                )
                            entries[k] = entry
                            copied += 1
                        if keyword_mapping(entry["source_flags"], keyword_map)[1]:
                            errors.append(
                                {"ref": ref, "reason": "unmapped_source_flags"}
                            )
                    except (imaplib.IMAP4.abort, ConnectionError, TimeoutError):
                        raise SourceError("connection_lost") from None
                    except (
                        OSError,
                        ValueError,
                        imaplib.IMAP4.error,
                        sqlite3.Error,
                    ) as error:
                        reason = (
                            str(error)
                            if isinstance(error, SourceError)
                            else "message_read_failed"
                        )
                        errors.append({"ref": ref, "reason": reason})
            except (OSError, ValueError, imaplib.IMAP4.error) as error:
                reason = (
                    str(error)
                    if isinstance(error, SourceError)
                    else "mailbox_read_failed"
                )
                errors.append({"ref": folder_ref, "reason": reason})
        if storage_bytes > max_bytes:
            errors.append(
                {"ref": archive.key(origin), "reason": "spool_size_limit_exceeded"}
            )
        if len(folders) > MAX_CURSORS:
            warnings.append({"ref": archive.key(origin), "reason": "catch_up_unavailable"})
        elif not errors:
            # Only a complete snapshot may say how far the source was read.
            manifest["source"] = {
                "key": source_identity(origin, source),
                "kind": source_kind,
                "reset": reset,
                "cursors": [
                    {
                        "folder": archive.key(origin, name),
                        "uid_validity": snapshots[name]["uidvalidity"],
                        "last_uid": max(
                            snapshots[name]["uids"] + snapshots[name].get("skipped_uids", []),
                            default=0,
                        ),
                    }
                    for name, _ in folders
                ],
            }
        manifest.update(complete=not errors, source_errors=errors, warnings=warnings)
        atomic_json(output / ".source.json", manifest)
        report = {
            "ok": not errors,
            "complete": not errors,
            "copied": copied,
            "repeated": repeated,
            "snapshot_messages": sum(len(s["uids"]) for s in snapshots.values()),
            "already_imported": sum(
                len(s.get("skipped_uids", [])) for s in snapshots.values()
            ),
            "source_reset": reset,
            "spool_bytes": storage_bytes,
            "errors": errors,
            "warnings": warnings,
        }
        atomic_json(output / "report.json", report)
        return report
    finally:
        database.close()


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--provider",
        choices=sorted(PROVIDERS),
        default="imap",
        help="gmail reads All Mail once and maps X-GM-LABELS to folders",
    )
    parser.add_argument("--host", help="IMAP host; gmail and outlook have presets")
    parser.add_argument("--port", type=int)
    parser.add_argument("--credentials", type=Path, required=True)
    parser.add_argument("--source", required=True, help="stable opaque source tag")
    selection = parser.add_mutually_exclusive_group(required=True)
    selection.add_argument(
        "--folder",
        action="append",
        help="exact selected source folder; repeat explicitly",
    )
    selection.add_argument(
        "--all-folders",
        action="store_true",
        help="LIST and snapshot every selectable folder",
    )
    selection.add_argument(
        "--label",
        action="append",
        help="gmail: import messages carrying this label; repeat explicitly",
    )
    selection.add_argument(
        "--all-labels",
        action="store_true",
        help="gmail: import every message in All Mail with all of its labels",
    )
    parser.add_argument(
        "--folder-map",
        type=Path,
        help="private JSON object: selected source folder or gmail label -> destination names",
    )
    parser.add_argument(
        "--keyword-map",
        type=Path,
        help="private JSON object: source flag -> explicit JMAP keyword",
    )
    parser.add_argument(
        "--since",
        type=Path,
        help="catch up: private file from `rox_import.py since`; skips imported mail",
    )
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--ca-file", help="optional additional trusted CA certificate")
    parser.add_argument(
        "--plain-loopback",
        action="store_true",
        help="allow plaintext only for a numeric loopback test server",
    )
    parser.add_argument("--max-bytes", type=int, default=2 * 1024**3)
    parser.add_argument("--max-messages", type=int, default=100000)
    args = parser.parse_args(argv)
    gmail_mode = args.provider == "gmail"
    if gmail_mode != bool(args.label or args.all_labels):
        parser.error("--label/--all-labels are required for and limited to --provider gmail")
    preset = PROVIDERS[args.provider]
    host = args.host or (preset and preset[0])
    port = args.port or (preset[1] if preset else 993)
    if not host:
        parser.error("--host is required for --provider imap")
    client = None
    try:
        auth = credentials(args.credentials)
        mapping = load_json(args.folder_map) if args.folder_map else {}
        keyword_map = validate_keyword_map(
            load_json(args.keyword_map) if args.keyword_map else None
        )
        if type(mapping) is not dict or (
            args.folder and set(mapping) - set(args.folder)
        ):
            raise SourceError("invalid_folder_mapping")
        gmail = (
            validate_gmail_options({"labels": args.label, "label_map": mapping})
            if gmail_mode
            else None
        )
        origin = archive.key(
            "imap-v1",
            host.lower().rstrip("."),
            port,
            auth["username"],
            args.plain_loopback,
        )
        since = (
            load_since(args.since, source_identity(origin, args.source))
            if args.since
            else None
        )
        client = connect(host, port, auth, args.plain_loopback, args.ca_file)
        folder_inventory = None
        if gmail_mode:
            require_gmail_extension(client)
            _, folder_inventory = discover_folders(client, inventory_only=True)
            folders = [(gmail_all_mail(folder_inventory), None)]
        elif args.all_folders:
            folders, folder_inventory = discover_folders(client, mapping)
        else:
            folders = [(name, mapping.get(name, [name])) for name in args.folder]
        report = capture(
            client,
            args.output,
            args.source,
            origin,
            folders,
            max_bytes=args.max_bytes,
            max_messages=args.max_messages,
            keyword_map=keyword_map,
            folder_inventory=folder_inventory,
            gmail=gmail,
            since=since,
        )
        print(json.dumps(report, separators=(",", ":")))
        return 0 if report["ok"] else 2
    except (OSError, ValueError, imaplib.IMAP4.error, sqlite3.Error) as error:
        reason = (
            str(error) if isinstance(error, SourceError) else "source_operation_failed"
        )
        print(
            json.dumps(
                {"ok": False, "complete": False, "errors": [{"reason": reason}]},
                separators=(",", ":"),
            )
        )
        return 1
    finally:
        if client is not None:
            with suppress(OSError, imaplib.IMAP4.error, SourceError):
                # LOGOUT never expunges. CLOSE would be unsafe on writable mailboxes.
                client.logout()
            with suppress(OSError, AttributeError):
                client.shutdown()


if __name__ == "__main__":
    sys.exit(main())
