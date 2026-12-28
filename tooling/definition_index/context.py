"""Compile and inspect a private lookup table for isolated worktree workers."""

import argparse
from contextlib import closing
import hashlib
import json
from pathlib import Path
import re
import sqlite3
import subprocess
import sys
import time
from tempfile import NamedTemporaryFile

from rox_automation.graph_context import clean_tree, lookup, private_path

HERE = Path(__file__).resolve().parent


def read_object(store, digest):
    if not re.fullmatch("[0-9a-f]{64}", digest):
        raise ValueError("invalid object id")
    path = store / "objects" / digest
    if path.is_symlink():
        raise ValueError("invalid object path")
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != digest:
        raise ValueError("graph object drift")
    return json.loads(raw)


def build(db, store, revision, tree):
    graph = read_object(store, revision)["graph"]
    definitions = graph["definitions"]
    ids = {key: i for i, key in enumerate(sorted(definitions))}
    db.executescript("""
        CREATE TABLE snapshot(version INTEGER, tree TEXT, revision TEXT);
        CREATE TABLE node(id INTEGER PRIMARY KEY, label TEXT, path TEXT, name TEXT, unresolved INTEGER);
        CREATE TABLE edge(caller INTEGER, target INTEGER);
    """)
    db.execute("INSERT INTO snapshot VALUES (1, ?, ?)", (tree, revision))
    for key, ident in ids.items():
        entry = read_object(store, definitions[key])
        path, _, suffix = key.rpartition("#")
        name = re.split(r"[:.]", suffix)[-1] if path else ""
        unresolved = sum(not b.startswith("declared:") for b in entry["boundaries"])
        db.execute("INSERT INTO node VALUES (?,?,?,?,?)", (ident, key, path, name, unresolved))
        db.executemany("INSERT INTO edge VALUES (?,?)", ((ident, ids[other]) for other in entry["calls"]))
    db.executescript("""
        CREATE UNIQUE INDEX key_lookup ON node(label);
        CREATE INDEX name_lookup ON node(name);
        CREATE INDEX file_lookup ON node(path, label);
        CREATE INDEX dependencies ON edge(caller,target);
        CREATE INDEX callers ON edge(target,caller);
    """)


def prepare(root, store, args):
    tree = clean_tree(root)
    contexts = store / "contexts"
    contexts.mkdir(exist_ok=True, mode=0o700)
    if private_path(contexts, root) != contexts:
        raise ValueError("invalid contexts path")
    objdir = store / "objects"
    if objdir.is_symlink() or (objdir.exists() and private_path(objdir, root) != objdir):
        raise ValueError("invalid objects path")
    cmd = ["bun", "--no-install", HERE / "index.mjs", "snapshot", store]
    if args.previous:
        cmd.extend(["--previous", args.previous])
    if args.bridges:
        cmd.extend(["--bridges", args.bridges.resolve(strict=True)])
    report = json.loads(subprocess.check_output(cmd, cwd=root))
    if any("file" in issue for issue in report["issues"]):
        raise ValueError("incomplete source scan, inspect the snapshot command for skipped files")
    revision = report["id"]
    if args.genome:
        bridge = HERE.parent / "genome" / "graph.mjs"
        linked = json.loads(subprocess.check_output(
            ["bun", "--no-install", bridge, store, revision], cwd=root
        ))
        report["genome"] = linked
        revision = linked["id"]

    # Keep the last good table if projection, indexing or validation fails.
    with NamedTemporaryFile(dir=contexts, delete=False) as temp:
        staging = Path(temp.name)
    try:
        with closing(sqlite3.connect(staging)) as db:
            build(db, store, revision, tree)
        if clean_tree(root) != tree:
            raise ValueError("checkout changed during preparation")
        staging.replace(contexts / (tree + ".sqlite"))
    finally:
        staging.unlink(missing_ok=True)
    return dict(report, tree=tree, contextRevision=revision)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("prepare")
    create.add_argument("store", type=Path)
    create.add_argument("--genome", action="store_true")
    create.add_argument("--watch", type=int, metavar="SECONDS", help="follow clean local Git tree changes")
    create.add_argument("--previous")
    create.add_argument("--bridges", type=Path)
    read = commands.add_parser("context")
    read.add_argument("store", type=Path)
    args = parser.parse_args()
    root = Path(subprocess.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip())
    store = private_path(args.store, root)
    if args.command == "prepare":
        if args.watch is None:
            return prepare(root, store, args)
        if args.watch < 1:
            raise ValueError("poll interval must be positive")
        # A single operator process owns the writes. Preserve the last published
        # revision through checkout changes and never run a build per agent.
        last_tree = None
        while True:
            try:
                if clean_tree(root) != last_tree:
                    report = prepare(root, store, args)
                    last_tree = report["tree"]
                    args.previous = report["id"]
                    print(json.dumps(report), flush=True)
            except subprocess.CalledProcessError as exc:
                if exc.cmd[0] != "git":
                    raise
                print("waiting for a clean checkout", file=sys.stderr)
            time.sleep(args.watch)
    return lookup(root, store / "contexts", sys.stdin.read(12000))


if __name__ == "__main__":
    try:
        print(json.dumps(main()))
    except KeyboardInterrupt:
        sys.exit(130)
    except (ValueError, OSError, sqlite3.Error, subprocess.SubprocessError, KeyError) as error:
        sys.exit(f"context unavailable: {error}")
