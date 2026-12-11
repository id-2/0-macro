#!/usr/bin/env python3
"""Plan and replay a path-level three-way merge without modifying the source Git repository."""

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import unicodedata
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple


PIN_NAMES = ("base", "rox", "upstream")
OID_BYTES = {"sha1": 20, "sha256": 32}
FILE_MODES = {b"100644", b"100755", b"120000"}
TREE_MODE = b"40000"
PLAN_FORMAT = "rox-sync-plan-v1"
RECEIPT_FORMAT = "rox-sync-receipt-v1"


class SyncError(Exception):
    pass


class Entry(NamedTuple):
    mode: bytes
    oid: bytes

    def record(self):
        return {"mode": text(self.mode), "oid": self.oid.decode("ascii")}


class Decision(NamedTuple):
    path: bytes
    owner: str
    base: Entry | None
    rox: Entry | None
    upstream: Entry | None
    source: str | None
    result: Entry | None

    def record(self):
        return {
            "path": text(self.path),
            "owner": self.owner,
            "base": self.base.record() if self.base else None,
            "rox": self.rox.record() if self.rox else None,
            "upstream": self.upstream.record() if self.upstream else None,
            "source": self.source,
            "result": self.result.record() if self.result else None,
        }


def text(raw):
    # ASCII JSON escaping makes surrogate-escaped Git path bytes reversible.
    return raw.decode("utf-8", "surrogateescape")


def json_bytes(value):
    return (json.dumps(value, sort_keys=True, ensure_ascii=True, indent=2) + "\n").encode("ascii")


def git_env():
    env = {key: value for key, value in os.environ.items() if not key.upper().startswith("GIT_")}
    env.update({
        "PATH": "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin",
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_NO_REPLACE_OBJECTS": "1",
        "GIT_NO_LAZY_FETCH": "1",
        "GIT_ALLOW_PROTOCOL": "",
        "GIT_TERMINAL_PROMPT": "0",
        "LC_ALL": "C",
    })
    return env


class Git:
    def __init__(self, root, env):
        self.env = env
        self.command = (
            "git", "--no-pager", "-C", str(root),
            "-c", "core.fsmonitor=false", "-c", "protocol.allow=never",
        )

    def run(self, *args, data=None):
        result = subprocess.run(
            (*self.command, *args), input=data, capture_output=True, env=self.env,
        )
        if result.returncode:
            raise SyncError(f"git {args[0]} failed: {text(result.stderr).strip()}")
        return result.stdout

    def objects(self):
        return subprocess.Popen(
            (*self.command, "cat-file", "--batch"),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
            env=self.env,
        )


class Repository:
    def __init__(self, path):
        root = path.resolve(strict=True)
        self.git = Git(root, git_env())
        self.object_format = self.git.run("rev-parse", "--show-object-format").decode("ascii").strip()
        if self.object_format not in OID_BYTES:
            raise SyncError(f"unsupported Git object format: {self.object_format}")
        self.oid_bytes = OID_BYTES[self.object_format]
        self.full_oid = re.compile(rb"[0-9a-f]{%d}" % (2 * self.oid_bytes))
        self.objects = self.git_path("--git-path", "objects")
        self.protected = {
            root, self.objects, self.git_path("--git-dir"), self.git_path("--git-common-dir"),
        }
        if self.git.run("rev-parse", "--is-bare-repository") == b"false\n":
            self.protected.add(self.git_path("--show-toplevel"))

    def git_path(self, *args):
        raw = self.git.run("rev-parse", "--path-format=absolute", *args).removesuffix(b"\n")
        return Path(os.fsdecode(raw)).resolve(strict=True)

    def new_output(self, path):
        path = path.parent.resolve(strict=True) / path.name
        if any(path.is_relative_to(root) for root in self.protected):
            raise SyncError("output must be outside the source repository and its Git metadata")
        if path.exists() or path.is_symlink():
            raise SyncError(f"output already exists: {path}")
        return path

    def pin_bytes(self, name, value):
        if not isinstance(value, str) or not value.isascii():
            raise SyncError(f"{name} must be a full lowercase {self.object_format} commit ID")
        oid = value.encode("ascii")
        if not self.full_oid.fullmatch(oid):
            raise SyncError(f"{name} must be a full lowercase {self.object_format} commit ID")
        return oid


def object_size(process, oid, kind):
    process.stdin.write(oid + b"\n")
    process.stdin.flush()
    header = process.stdout.readline()
    fields = header.removesuffix(b"\n").split(b" ")
    if not header.endswith(b"\n") or len(fields) != 3 or fields[:2] != [oid, kind] or not fields[2].isdigit():
        raise SyncError(f"{oid.decode('ascii')} is not an available {kind.decode('ascii')} object")
    return int(fields[2])


def read_object(process, oid, kind):
    size = object_size(process, oid, kind)
    data = process.stdout.read(size)
    if len(data) != size or process.stdout.read(1) != b"\n":
        raise SyncError(f"incomplete Git object: {oid.decode('ascii')}")
    return data


def parse_tree(raw, tree_oid, oid_bytes):
    offset = 0
    previous = b""
    names = set()
    entries = []
    while offset < len(raw):
        space = raw.find(b" ", offset)
        nul = raw.find(b"\0", offset)
        end = nul + 1 + oid_bytes
        if not offset < space < nul or end > len(raw):
            raise SyncError(f"malformed Git tree: {tree_oid.decode('ascii')}")
        mode = raw[offset:space]
        name = raw[space + 1:nul]
        order_key = name + (b"/" if mode == TREE_MODE else b"")
        if not name or b"/" in name or name in names or order_key <= previous:
            raise SyncError(f"invalid path or ordering in Git tree: {tree_oid.decode('ascii')}")
        entries.append((name, Entry(mode, raw[nul + 1:end].hex().encode("ascii"))))
        names.add(name)
        previous = order_key
        offset = end
    return entries


def owner_for(path):
    parts = path.split(b"/", 2)
    area = parts[0]
    if area in {b".github", b".agents", b"tooling", b"scripts"}:
        return "automation"
    if area in {b"docker", b"infra", b"deploy"}:
        return "self-hosting"
    if area == b"docs":
        return "docs"
    if area in {b"apps", b"crates", b"packages", b"services"} and len(parts) > 1:
        return text(area + b"/" + parts[1])
    if len(parts) > 1:
        return text(area)
    return "root"


def blocker(reason, source, paths, **details):
    paths = sorted(set(paths))
    return {
        "reason": reason,
        "input": source,
        "paths": [text(path) for path in paths],
        "owners": sorted({owner_for(path) for path in paths}),
        **details,
    }


def snapshot(process, repo, source, oid, trees):
    commit = read_object(process, oid, b"commit")
    first = commit.partition(b"\n")[0]
    tree_oid = first.removeprefix(b"tree ")
    if not first.startswith(b"tree ") or not repo.full_oid.fullmatch(tree_oid):
        raise SyncError(f"invalid tree header in {source} commit {oid.decode('ascii')}")

    files = {}
    blockers = []
    pending = [(b"", tree_oid)]
    while pending:
        prefix, tree_oid = pending.pop()
        if tree_oid not in trees:
            raw = read_object(process, tree_oid, b"tree")
            trees[tree_oid] = parse_tree(raw, tree_oid, repo.oid_bytes)
        tree = trees[tree_oid]
        if prefix and not tree:
            blockers.append(blocker("empty-subtree", source, [prefix[:-1]]))
        for name, entry in tree:
            path = prefix + name
            if name.lower() in {b".", b"..", b".git"}:
                blockers.append(blocker("unsafe-path", source, [path]))
            if entry.mode == TREE_MODE:
                pending.append((path + b"/", entry.oid))
            else:
                files[path] = entry
                if entry.mode not in FILE_MODES:
                    blockers.append(blocker("unsupported-mode", source, [path], mode=text(entry.mode)))
    return files, blockers


def verify_blobs(repo, selected):
    oids = sorted({entry.oid for entry in selected.values()})
    if not oids:
        return
    buffer = memoryview(bytearray(256 * 1024))
    with repo.git.objects() as process:
        for oid in oids:
            remaining = object_size(process, oid, b"blob")
            digest = hashlib.new(repo.object_format)
            digest.update(f"blob {remaining}\0".encode("ascii"))
            while remaining:
                count = process.stdout.readinto(buffer[:min(remaining, len(buffer))])
                if not count:
                    raise SyncError(f"incomplete Git object: {oid.decode('ascii')}")
                digest.update(buffer[:count])
                remaining -= count
            if process.stdout.read(1) != b"\n":
                raise SyncError(f"invalid Git object boundary: {oid.decode('ascii')}")
            if digest.hexdigest().encode("ascii") != oid:
                raise SyncError(f"Git blob contents do not match object ID {oid.decode('ascii')}")
        process.stdin.close()
        if process.stdout.read(1):
            raise SyncError("unexpected trailing output from git cat-file")
    if process.returncode:
        raise SyncError("git cat-file failed while reading replay blobs")


def collisions(files, source):
    # Check directory prefixes too: A/x and a/y collide even though the file names differ.
    spellings = defaultdict(dict)
    for path in sorted(files):
        prefix = b""
        folded = []
        parts = path.split(b"/")
        for index, name in enumerate(parts, 1):
            prefix = prefix + b"/" + name if prefix else name
            folded.append(unicodedata.normalize("NFC", text(name).casefold()))
            spellings[tuple(folded)].setdefault((prefix, index < len(parts)), path)

    found = []
    for matches in spellings.values():
        if len(matches) < 2:
            continue
        witnesses = matches.values()
        if len({is_dir for _, is_dir in matches}) > 1:
            found.append(blocker("file-directory-collision", source, witnesses))
        if len({prefix for prefix, _ in matches}) > 1:
            found.append(blocker("case-collision", source, witnesses))
    return found


def decide_group(group, snapshots):
    owner, paths = group
    decisions = []
    for path in paths:
        base, rox, upstream = (files.get(path) for files in snapshots)
        if rox == base:
            source, result = "upstream", upstream
        elif upstream == base:
            source, result = "rox", rox
        elif rox == upstream:
            source, result = "equal", rox
        else:
            source, result = None, None
        decisions.append(Decision(path, owner, base, rox, upstream, source, result))
    return decisions


def build_plan(repo, pins, jobs):
    pin_oids = {name: repo.pin_bytes(name, pins[name]) for name in PIN_NAMES}
    trees = {}
    snapshots = []
    blockers = []
    with repo.git.objects() as process:
        for source, oid in pin_oids.items():
            files, issues = snapshot(process, repo, source, oid, trees)
            snapshots.append(files)
            blockers.extend(issues)
            blockers.extend(collisions(files, source))
    if process.returncode:
        raise SyncError("git cat-file failed while reading inputs")

    groups = defaultdict(list)
    for path in sorted(set().union(*snapshots)):
        groups[owner_for(path)].append(path)
    ordered_groups = sorted(groups.items())
    if jobs > 1 and len(ordered_groups) > 1:
        with ThreadPoolExecutor(max_workers=min(jobs, len(ordered_groups))) as workers:
            grouped = list(workers.map(lambda group: decide_group(group, snapshots), ordered_groups))
    else:
        grouped = [decide_group(group, snapshots) for group in ordered_groups]
    decisions = sorted((decision for group in grouped for decision in group), key=lambda row: row.path)
    selected = {}
    conflicts = Counter()
    changed = Counter()
    for row in decisions:
        if row.source is None:
            blockers.append(blocker("path-conflict", "result", [row.path]))
            conflicts[row.owner] += 1
        else:
            if row.result is not None:
                selected[row.path] = row.result
            if row.result != row.base:
                changed[row.owner] += 1
    blockers.extend(collisions(selected, "result"))
    unique_blockers = {json_bytes(issue): issue for issue in blockers}

    plan = {
        "format": PLAN_FORMAT,
        "scope": "planning-only",
        "object_format": repo.object_format,
        "pins": pins,
        "groups": {
            owner: {"paths": len(paths), "changed": changed[owner], "conflicts": conflicts[owner]}
            for owner, paths in ordered_groups
        },
        "paths": [row.record() for row in decisions],
        "blockers": [unique_blockers[key] for key in sorted(unique_blockers)],
    }
    return plan, selected


def alternate_path(path):
    # Git unquotes a C-style value before splitting its alternate-directory list.
    raw = os.fsencode(path)
    quoted = "".join(
        chr(byte) if 32 <= byte < 127 and byte not in (34, 92) else f"\\{byte:03o}"
        for byte in raw
    )
    return f'"{quoted}"'


def replay_tree(repo, selected, scratch_parent):
    with tempfile.TemporaryDirectory(prefix="rox-sync-", dir=scratch_parent) as name:
        scratch = Path(name)
        env = repo.git.env.copy()
        git = Git(scratch, env)
        git.run("init", "--quiet", "--bare", "--template=", f"--object-format={repo.object_format}")
        env["GIT_ALTERNATE_OBJECT_DIRECTORIES"] = alternate_path(repo.objects)
        # These are Git-index paths, not native file names; collisions were checked in the plan.
        args = ("-c", "core.ignoreCase=false", "-c", "core.protectHFS=false", "-c", "core.protectNTFS=false")
        index_info = b"".join(
            entry.mode + b" " + entry.oid + b"\t" + path + b"\0"
            for path, entry in selected.items()
        )
        git.run(*args, "update-index", "-z", "--index-info", data=index_info)
        tree = git.run("write-tree").strip()
        if not repo.full_oid.fullmatch(tree):
            raise SyncError("git write-tree did not return a full tree ID")
        return tree.decode("ascii")


def read_plan(path):
    data = path.read_bytes()
    try:
        plan = json.loads(data)
    except (ValueError, RecursionError) as exc:
        raise SyncError("invalid plan JSON") from exc
    if not isinstance(plan, dict) or plan.get("format") != PLAN_FORMAT:
        raise SyncError("unsupported plan format")
    pins = plan.get("pins")
    if not isinstance(pins, dict) or set(pins) != set(PIN_NAMES):
        raise SyncError("plan does not contain the three required commit pins")
    return data, pins


def new_json(path, data):
    with path.open("xb") as output:
        output.write(data)


def cli():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    plan = commands.add_parser("plan", help="report deterministic path decisions for three commits")
    replay = commands.add_parser("replay", help="recheck a clean plan and report the resulting tree ID")
    for command in (plan, replay):
        command.add_argument("--repo", required=True, type=Path)
        command.add_argument("--output", required=True, type=Path, metavar="NEW.json")
        command.add_argument("--jobs", type=int, default=1, metavar="N")
    for pin in PIN_NAMES:
        plan.add_argument(f"--{pin}", required=True, metavar="FULLSHA")
    replay.add_argument("--plan", required=True, type=Path, metavar="PLAN")
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    return args


def main():
    args = cli()
    try:
        repo = Repository(args.repo)
        output = repo.new_output(args.output)
        if args.command == "plan":
            pins = {name: getattr(args, name) for name in PIN_NAMES}
            plan, _ = build_plan(repo, pins, args.jobs)
            new_json(output, json_bytes(plan))
            print(f"plan: {len(plan['paths'])} path(s), {len(plan['blockers'])} blocker(s) (planning only)")
            return 2 if plan["blockers"] else 0

        expected, pins = read_plan(args.plan)
        plan, selected = build_plan(repo, pins, args.jobs)
        if json_bytes(plan) != expected:
            raise SyncError("plan does not match the regenerated manifest")
        if plan["blockers"]:
            print(f"rox-sync: replay blocked by {len(plan['blockers'])} issue(s)", file=sys.stderr)
            return 2
        verify_blobs(repo, selected)
        tree = replay_tree(repo, selected, output.parent)
        receipt = {
            "format": RECEIPT_FORMAT,
            "object_format": repo.object_format,
            "pins": pins,
            "plan_sha256": hashlib.sha256(expected).hexdigest(),
            "tree": tree,
        }
        new_json(output, json_bytes(receipt))
        print(f"replay: tree {tree}")
        return 0
    except (SyncError, OSError, RuntimeError) as exc:
        print(f"rox-sync: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
