"""Apply a batch to a local period or replay it without writing."""

import argparse
import fcntl
import json
import os
from pathlib import Path
import sys
from tempfile import NamedTemporaryFile

from dashboard import dashboard
from ledger import Ledger, require


def unique_fields(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, f"duplicate field: {key}")
        result[key] = value
    return result


def read_events(source):
    events = json.loads(source, object_pairs_hook=unique_fields)
    require(isinstance(events, list), "expected a JSON array")
    return events


def replace(path, ledger, directory):
    temp = NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, delete=False)
    try:
        with temp:
            temp.write("[\n" + ",\n".join(ledger.events.values()) + "\n]\n")
            temp.flush()
            os.fsync(temp.fileno())
        os.replace(temp.name, path)
        os.fsync(directory)
    finally:
        Path(temp.name).unlink(missing_ok=True)


def transact(period, events, *, commit=False, at=None, queue=False, html=False):
    """A directory lock survives atomic journal replacement by another process."""
    require(not html or not (commit or events or queue), "HTML is for committed reports only")
    require(not queue or not commit, "queue is read only")
    require(not commit or at is None, "only a preview can fork from an earlier event")
    if commit:
        period.mkdir(mode=0o700, parents=True, exist_ok=True)
    if not period.exists():
        require(not queue, "open a period first")
        return fold([], events, at).report()

    path = period / "factory-v1.json"
    directory = os.open(period, os.O_RDONLY | os.O_DIRECTORY)
    try:
        fcntl.flock(directory, fcntl.LOCK_EX if commit else fcntl.LOCK_SH)
        require(not path.is_symlink(), "refusing journal symlink")
        journal = read_events(path.read_text(encoding="utf-8")) if path.exists() else []
        if queue:
            ledger = fold(journal, [], at)
            require(ledger.policy, "open a period first")
            return ledger.queue(events)
        ledger = fold(journal, events, at)
        report = ledger.report()
        if html:
            return dashboard(report, ledger.policy)
        if commit and len(ledger.events) > len(journal):
            replace(path, ledger, directory)
        return report
    finally:
        os.close(directory)


def fold(journal, events, at=None):
    if at is not None:
        require(0 <= at <= len(journal), "invalid fork point")
    committed = journal[:at]
    ledger = Ledger()
    for index, event in enumerate(committed + events, 1):
        try:
            ledger.apply(event)
        except ValueError as reason:
            raise ValueError(f"event {index}: {reason}") from reason
        if index <= len(committed):
            require(len(ledger.events) == index, "duplicate in persisted journal")
    return ledger


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    cmd = parser.add_subparsers(dest="command", required=True)
    for command in ("apply", "preview", "report", "queue"):
        sub = cmd.add_parser(command)
        sub.add_argument("period", type=Path, help="operator-controlled period directory")
        if command != "report":
            sub.add_argument("batch", help="JSON event array or - for standard input")
        if command == "report":
            sub.add_argument("--html", action="store_true", help="aggregate-only offline report")
        if command != "apply":
            sub.add_argument("--at", type=int, help="fork after this many committed events")
    args = parser.parse_args()
    events = []
    if args.command != "report":
        raw = sys.stdin.read() if args.batch == "-" else Path(args.batch).read_text(encoding="utf-8")
        events = read_events(raw)
        require(events, "empty batch")
    if args.command == "report" and args.html:
        print(transact(args.period, [], at=args.at, html=True))
        return
    if args.command == "queue":
        result, skipped = transact(args.period, events, at=args.at, queue=True)
        for key, reason in skipped:
            print(f"skipped {key}: {reason}", file=sys.stderr)
    else:
        result = transact(args.period, events, commit=args.command == "apply",
                          at=getattr(args, "at", None))
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, RecursionError) as error:
        sys.exit(f"factory: {error}")
