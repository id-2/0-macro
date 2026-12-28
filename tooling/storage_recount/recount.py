#!/usr/bin/env python3
"""Count uploads stored before `document_storage_usage` existed.

Reads a listing of the document bucket and compares it with RoxDB. Without
`--execute` it only reports. See docs/runbooks/storage-usage-recount.md.
"""

from __future__ import annotations

import argparse
import json
import re
import shlex
import subprocess
import sys
from collections.abc import Iterable, Iterator
from datetime import datetime, timezone
from pathlib import Path

SQL = Path(__file__).with_name("recount.sql")
SUCCESS, FAILED, REFUSED = 0, 1, 3

# `{owner}/{document}/{version}`; old objects can carry an extension.
VERSION_KEY = re.compile(r"^[^/]+/([^/]+)/(\d{1,18})(?:\.\w+)?$")
ORIGINAL_KEY = re.compile(r"^[^/]+/([^/]+)/original\.docx$")
PART_KEY = re.compile(r"^[0-9a-fA-F]{64}$")
UUID = re.compile(r"^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$")


class Refused(Exception):
    """The run stopped before changing anything."""


def parse_key(key: str) -> tuple[str, str, str] | None:
    """What a key stores: a version, an original Word file or a Word part."""
    if match := VERSION_KEY.match(key):
        return "version", match[1], str(int(match[2]))
    if match := ORIGINAL_KEY.match(key):
        return "original", match[1], ""
    if PART_KEY.match(key):
        return "part", key.lower(), ""
    return None


def read_listing(lines: Iterable[str]) -> tuple[list[str], int, int]:
    """COPY rows, objects read, and objects that are no stored version.

    Owners are left out: keys hold email addresses, and ids are enough.
    """
    rows: list[str] = []
    objects = skipped = 0
    for number, line in enumerate(lines, 1):
        line = line.rstrip("\r\n")
        if not line or line == "None":
            continue
        key, separator, size = line.rpartition("\t")
        if not separator or not size.isascii() or not size.isdigit():
            raise Refused(f"listing line {number} is not `key<TAB>size`")
        objects += 1
        parsed = parse_key(key)
        if parsed is None or "\\" in key or "\t" in key:
            skipped += 1
            continue
        rows.append("\t".join((*parsed, size)))
    if not objects:
        raise Refused("the listing is empty")
    return rows, objects, skipped


class Database:
    """RoxDB through psql, so the tool needs no driver on the server."""

    def __init__(self, command: str) -> None:
        self.command = [
            *shlex.split(command),
            *("-X", "-q", "-A", "-t", "-v", "ON_ERROR_STOP=0", "-f", "-"),
        ]

    def run(self, script: Iterable[str]) -> list[dict]:
        """The JSON rows a script printed. Any SQL error fails the run."""
        done = subprocess.run(
            self.command,
            input="".join(script),
            capture_output=True,
            text=True,
            check=False,
        )
        rows = [json.loads(line) for line in done.stdout.splitlines() if line]
        errors = [line for line in done.stderr.splitlines() if "ERROR" in line]
        if done.returncode or errors:
            # Only the message: a DETAIL line can quote a row.
            for line in errors[:20] or ["psql failed; is --psql right?"]:
                print(line, file=sys.stderr)
        return [*rows, *({"kind": "error"} for _ in errors or [0] * done.returncode)]

    def database(self) -> str:
        rows = self.run(
            ["SELECT json_build_object('kind', 'database', 'name', current_database());\n"]
        )
        if len(rows) != 1 or rows[0]["kind"] != "database":
            raise Refused("could not connect to the database")
        return rows[0]["name"]


def script(rows: list[str], step: str, run_at: str = "") -> Iterator[str]:
    """Loads the listing into a session's temporary table and runs a step."""
    yield f"\\set step {step}\n\\set run_at '{run_at}'\n"
    head, copy, tail = SQL.read_text().partition("-- listing goes here\n")
    assert copy
    yield head
    yield "COPY listed (kind, id, version, size_bytes) FROM STDIN;\n"
    yield from (f"{row}\n" for row in rows)
    yield "\\.\n"
    yield tail


def plan(database: Database, rows: list[str]) -> tuple[dict, list[dict]]:
    found = database.run(script(rows, "plan"))
    totals = [row for row in found if row["kind"] == "total"]
    if len(totals) != 1 or any(row["kind"] == "error" for row in found):
        raise Refused("could not compare the listing with the database")
    return totals[0], [row for row in found if row["kind"] == "account"]


def report(totals: dict, accounts: list[dict], as_json: bool) -> None:
    if as_json:
        print(json.dumps({"total": totals, "accounts": accounts}))
        return
    print("account\tcounted_now\tto_add\tafter\tno_object\tstate")
    for row in accounts:
        print(
            f"{row['account']}\t{row['used_bytes']}\t{row['add_bytes']}\t"
            f"{row['used_bytes'] + row['add_bytes']}\t{row['no_object']}\t{row['state']}"
        )
    print(" ".join(f"{key}={value}" for key, value in totals.items() if key != "kind"))


def confirm(database: str, accounts: int) -> bool:
    if not (sys.stdin.isatty() and sys.stderr.isatty()):
        raise Refused("use a terminal or pass --yes")
    print(
        f"Recount {accounts} accounts in {database}? Type 'yes' to proceed: ",
        end="",
        file=sys.stderr,
        flush=True,
    )
    return sys.stdin.readline().strip() == "yes"


def recount(args: argparse.Namespace) -> int:
    with open(args.listing, encoding="utf-8") as listing:
        rows, objects, skipped = read_listing(listing)
    database = Database(args.psql)
    name = database.database()
    totals, accounts = plan(database, rows)
    totals = {"mode": "execute" if args.execute else "dry_run", **totals}
    totals |= {"objects": objects, "other_objects": skipped}
    report(totals, accounts, args.json)
    if not args.execute:
        return SUCCESS

    if args.database != name:
        raise Refused("--database does not name the connected database")
    if totals["no_object"] > args.allow_no_object:
        raise Refused(
            f"{totals['no_object']} versions have no object; check the bucket, "
            "then pass that number as --allow-no-object"
        )
    due = [row["account"] for row in accounts if row["state"] == "due"]
    if not due:
        print("Nothing to recount.", file=sys.stderr)
        return SUCCESS
    if not args.yes and not confirm(name, len(due)):
        raise Refused("confirmation was not received")

    # Written first: whatever happens next, --undo knows what to look at.
    run_at = datetime.now(timezone.utc).isoformat(timespec="microseconds")
    try:
        with open(args.journal, "x", encoding="utf-8") as journal:
            json.dump({"database": name, "run_at": run_at, "accounts": due}, journal)
    except FileExistsError:
        raise Refused("the journal exists; name a new file") from None

    done = database.run(script(rows, "execute", run_at))
    counted = [row for row in done if row["kind"] == "counted"]
    result = {
        "accounts_recounted": len(counted),
        "accounts_left": len(due) - len(counted),
        "versions_added": sum(row["versions"] for row in counted),
        "bytes_added": sum(row["bytes"] for row in counted),
        "journal": str(args.journal),
    }
    print(json.dumps(result) if args.json else " ".join(f"{k}={v}" for k, v in result.items()))
    if result["accounts_left"]:
        print("Some accounts were left as they were. Run it again.", file=sys.stderr)
        return FAILED
    return SUCCESS


def undo(args: argparse.Namespace) -> int:
    with open(args.undo, encoding="utf-8") as file:
        journal = json.load(file)
    run_at = datetime.fromisoformat(journal["run_at"]).isoformat(timespec="microseconds")
    accounts = journal["accounts"]
    if not all(UUID.match(account) for account in accounts):
        raise Refused("the journal is damaged")
    database = Database(args.psql)
    name = database.database()
    if not name == args.database == journal["database"]:
        raise Refused("--database, the journal and the connected database differ")
    if not args.yes and not confirm(name, len(accounts)):
        raise Refused("confirmation was not received")
    rows = database.run(
        "BEGIN;\n"
        f"DELETE FROM document_storage_usage WHERE account_id = '{account}' AND created_at = '{run_at}';\n"
        "UPDATE storage_accounts SET usage_complete = FALSE, updated_at = now()\n"
        f"WHERE owner_kind = 'account' AND owner_id = '{account}';\n"
        "COMMIT;\n"
        for account in accounts
    )
    print(f"accounts_undone={len(accounts) - len(rows)} failed={len(rows)}")
    return FAILED if rows else SUCCESS


def parser() -> argparse.ArgumentParser:
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--psql", required=True, help="command that opens psql on RoxDB")
    source = cli.add_mutually_exclusive_group(required=True)
    source.add_argument("--listing", help="file of `key<TAB>size` lines")
    source.add_argument("--undo", metavar="JOURNAL", help="take back an earlier run")
    cli.add_argument("--execute", action="store_true", help="write; the default only reports")
    cli.add_argument("--database", help="database name, required to write")
    cli.add_argument("--journal", help="new file naming the accounts, required to write")
    cli.add_argument("--allow-no-object", type=int, default=0, metavar="N")
    cli.add_argument("--yes", action="store_true", help="do not ask")
    cli.add_argument("--json", action="store_true")
    return cli


def main(argv: list[str] | None = None) -> int:
    cli = parser()
    args = cli.parse_args(argv)
    if (args.execute or args.undo) and not args.database:
        cli.error("--database is required to write")
    if args.execute and (args.undo or not args.journal):
        cli.error("--execute needs --listing and --journal")
    try:
        return undo(args) if args.undo else recount(args)
    except (Refused, OSError) as error:
        print(f"Refused: {error}", file=sys.stderr)
        return REFUSED


if __name__ == "__main__":
    sys.exit(main())
