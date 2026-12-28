"""Atomic, version-pinned publication into an existing frontend bind mount."""

from __future__ import annotations

from contextlib import contextmanager
from dataclasses import dataclass
from datetime import datetime, timezone
import fcntl
import hashlib
from html.parser import HTMLParser
import json
import math
import os
from pathlib import Path, PurePosixPath
import pwd
import re
import shutil
import stat
import subprocess
import tempfile
import time
from typing import Iterator, Mapping, TypedDict
from urllib.parse import unquote, urlsplit


METADATA_FILES = ("bundle-manifest.json", "semver.txt", "index.html")
MIN_FREE_BYTES = 1024**3
RECEIPT_NAME = "frontend-publish.json"
SNAPSHOT_NAME = "previous-frontend"


class ReleaseError(RuntimeError):
    """A failed release precondition; no automatic retry or cleanup is safe."""


@dataclass(frozen=True)
class ReleaseTarget:
    live: Path
    releases: Path
    lock: Path
    container: str
    mount: str
    origin: str
    state: Path | None = None


class FileInfo(TypedDict):
    sha: str
    size: int
    uid: int
    gid: int
    mode: int


def _require(condition: object, message: str) -> None:
    if not condition:
        raise ReleaseError(message)


def validate_origin(origin: str) -> str:
    _require(isinstance(origin, str) and not any(char.isspace() for char in origin), "Invalid public origin")
    origin = origin.rstrip("/")
    try:
        parsed = urlsplit(origin)
        port = parsed.port
    except ValueError as error:
        raise ReleaseError("Invalid public origin") from error
    _require(parsed.scheme == "https" and parsed.hostname and not parsed.username and not parsed.password
             and not parsed.path and not parsed.query and not parsed.fragment
             and "?" not in origin and "#" not in origin,
             "Expected a credential-free HTTPS origin")
    _require(port is None or 0 < port <= 65535, "Invalid public origin port")
    return origin


def _path(path: Path, kind: str, *, missing: bool = False) -> Path:
    path = Path(path)
    _require(path.is_absolute() and ".." not in path.parts, "Paths must be absolute and contain no parent traversal")
    for item in (*reversed(path.parents), path):
        try:
            info = item.lstat()
        except FileNotFoundError:
            _require(missing, f"Required path does not exist: {item}")
            continue
        expected = kind if item == path else "directory"
        correct = stat.S_ISDIR(info.st_mode) if expected == "directory" else stat.S_ISREG(info.st_mode)
        _require(correct, f"Symlink or unexpected path type: {item}")
    return path


def _inside(path: Path, directory: Path) -> bool:
    return path == directory or directory in path.parents


def _safe_env() -> dict[str, str]:
    return {
        "PATH": os.defpath,
        "LC_ALL": "C",
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_TERMINAL_PROMPT": "0",
    }


def _command(args: list[str], *, env: Mapping[str, str] | None = None,
             allowed: tuple[int, ...] = (0,), owner: int | None = None) -> str:
    identity = {}
    if owner is not None and owner != os.geteuid():
        _require(os.geteuid() == 0, "Git inspection requires the checkout owner or a publisher able to drop privileges")
        try:
            primary_group = pwd.getpwuid(owner).pw_gid
        except KeyError as error:
            raise ReleaseError("Checkout owner has no local account") from error
        identity = {"user": owner, "group": primary_group, "extra_groups": []}
    try:
        result = subprocess.run(
            args, capture_output=True, text=True, timeout=60, check=False,
            env=dict(env) if env is not None else _safe_env(), stdin=subprocess.DEVNULL,
            **identity,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        raise ReleaseError(f"{args[0]} inspection could not complete") from error
    _require(result.returncode in allowed, f"{args[0]} inspection failed (exit {result.returncode})")
    return result.stdout.strip()


def state_root(target: ReleaseTarget) -> Path:
    return target.state if target.state is not None else target.live.parent / "release-state"


def state_dir(target: ReleaseTarget, source: Path) -> Path:
    return state_root(target) / source.parent.name


def _validate_state_root(target: ReleaseTarget, *, create: bool = False) -> Path:
    live = _path(target.live, "directory")
    releases = _path(target.releases, "directory")
    sroot = _path(state_root(target), "directory", missing=True)
    _require(sroot.parent != sroot, "Invalid publisher state root")
    parent = _path(sroot.parent, "directory")
    _require(not _inside(sroot, live) and not _inside(live, sroot), "Live and publisher state trees must be separate")
    _require(not _inside(sroot, releases) and not _inside(releases, sroot), "Release and publisher state trees must be separate")
    euid = os.geteuid()
    parent_info = parent.lstat()
    _require(
        parent_info.st_uid == euid and (stat.S_IMODE(parent_info.st_mode) & 0o022) == 0,
        "Publisher state parent must be owned by the publisher and not group/world-writable",
    )
    for ancestor in reversed(parent.parents):
        anc_info = ancestor.lstat()
        _require(anc_info.st_uid in (0, euid), "Publisher state ancestor has untrusted ownership")
        anc_mode = stat.S_IMODE(anc_info.st_mode)
        _require(
            (anc_mode & 0o022) == 0 or (anc_info.st_uid == 0 and bool(anc_info.st_mode & stat.S_ISVTX)),
            "Publisher state ancestor is group/world-writable",
        )
    if not sroot.exists() and create:
        sroot.mkdir(mode=0o700)
        _sync_directory(parent)
    if sroot.exists():
        _path(sroot, "directory")
        sroot_info = sroot.lstat()
        _require(
            sroot_info.st_uid == euid and stat.S_IMODE(sroot_info.st_mode) == 0o700,
            "Publisher state root must be owned by the publisher with mode 0700",
        )
    return sroot


def ensure_state_dir(target: ReleaseTarget, source: Path, *, create: bool = True) -> Path:
    sroot = _validate_state_root(target, create=create)
    sdir = _path(sroot / source.parent.name, "directory", missing=True)
    euid = os.geteuid()
    if not sdir.exists() and create:
        sdir.mkdir(mode=0o700)
        _sync_directory(sroot)
    if sdir.exists():
        _path(sdir, "directory")
        sdir_info = sdir.lstat()
        _require(
            sdir_info.st_uid == euid and stat.S_IMODE(sdir_info.st_mode) == 0o700,
            "Publisher release state directory must be owned by the publisher with mode 0700",
        )
        for name in (RECEIPT_NAME, "frontend-verification.json"):
            item = _path(sdir / name, "file", missing=True)
            if item.exists():
                item_info = item.lstat()
                _require(
                    item_info.st_uid == euid and (stat.S_IMODE(item_info.st_mode) & 0o022) == 0,
                    "Publisher receipt has untrusted ownership or mode",
                )
        _path(sdir / SNAPSHOT_NAME, "directory", missing=True)
    return sdir


def check_container_mount(target: ReleaseTarget) -> None:
    live = _path(target.live, "directory")
    raw = _command([
        "docker", "inspect", "--format",
        '{"status":{{json .State.Status}},"mounts":{{json .Mounts}}}', target.container,
    ])
    try:
        inspected = json.loads(raw)
    except json.JSONDecodeError as error:
        raise ReleaseError("Container inspection returned invalid JSON") from error
    _require(isinstance(inspected, dict) and isinstance(inspected.get("mounts"), list), "Invalid container inspection")
    mounts = [item for item in inspected["mounts"] if isinstance(item, dict) and item.get("Destination") == target.mount]
    _require(
        inspected.get("status") == "running" and len(mounts) == 1
        and mounts[0].get("Type") == "bind" and mounts[0].get("Source") == str(live),
        "Running container bind mount does not match the release target",
    )


@contextmanager
def release_lock(target: ReleaseTarget, source: Path, *, check_mount: bool = True) -> Iterator[None]:
    """Validate paths, own the lock for the full operation, and confirm the live mount."""
    live = _path(target.live, "directory")
    _require(validate_origin(target.origin) == target.origin, "Target origin must be normalized")
    releases = _path(target.releases, "directory")
    source = _path(source, "directory")
    _require(not _inside(live, releases) and not _inside(releases, live), "Live and release trees must be separate")
    _require(source.name == "source" and source.parent.parent == releases, "Source must be releases/<id>/source")
    _require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}", source.parent.name), "Invalid release ID")
    sroot = _validate_state_root(target, create=False)
    ensure_state_dir(target, source, create=False)
    lock = _path(target.lock, "file", missing=True)
    _require(lock.parent.is_dir(), "Lock parent must already exist")
    _require(
        not _inside(lock, live) and not _inside(lock, source.parent) and not _inside(lock, sroot),
        "Lock must be outside the payload and release",
    )
    _require(target.container and not any(ord(char) < 32 for char in target.container), "Invalid container name")
    _require(PurePosixPath(target.mount).is_absolute() and ".." not in PurePosixPath(target.mount).parts, "Invalid container mount")
    _path(source.parent / "frontend-build.json", "file", missing=True)
    fd = os.open(lock, os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW | os.O_CLOEXEC, 0o600)
    try:
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as error:
            raise ReleaseError("Another frontend operation owns the release lock") from error
        if check_mount:
            check_container_mount(target)
        yield
    finally:
        fcntl.flock(fd, fcntl.LOCK_UN)
        os.close(fd)


def _source_git(source: Path, *args: str, env: Mapping[str, str] | None = None,
                allowed: tuple[int, ...] = (0,)) -> str:
    # Local Git filters can execute build-user code even during status. Inspect
    # as the checkout owner, never as a more privileged publisher; keep Git's
    # ownership checks instead of granting safe.directory trust.
    owner = source.stat().st_uid
    prefix = ["git", "--no-optional-locks", "-c", "core.fsmonitor=false", "-C", str(source)]
    return _command([*prefix, *args], env=env, allowed=allowed, owner=owner)


def validate_source(source: Path, sha: str, *, env: Mapping[str, str] | None = None) -> str:
    """Require a clean detached checkout of sha; return its immutable Git tree."""
    source = _path(source, "directory")
    _require(re.fullmatch(r"[0-9a-f]{40}", sha), "A full lowercase 40-character commit SHA is required")
    def git(*args: str, allowed: tuple[int, ...] = (0,)) -> str:
        return _source_git(source, *args, env=env, allowed=allowed)
    _require(git("rev-parse", "--show-toplevel") == str(source), "Source is not the Git worktree root")
    _require(git("rev-parse", "HEAD") == sha, "Source SHA differs from the requested release")
    _require(not git("symbolic-ref", "--quiet", "HEAD", allowed=(0, 1)), "Source HEAD must be detached")
    # Git ignores generated dist/node_modules/Wasm outputs according to the checkout's rules.
    _require(not git("status", "--porcelain=v1", "--untracked-files=all"), "Source has tracked or untracked changes")
    tree = git("rev-parse", "HEAD^{tree}")
    _require(re.fullmatch(r"[0-9a-f]{40}", tree), "Invalid source tree identity")
    return tree


def digest(path: Path) -> str:
    _path(path, "file")
    result = hashlib.sha256()
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC)
    with os.fdopen(fd, "rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(chunk)
    return result.hexdigest()


def _attributes(info: os.stat_result) -> dict[str, int]:
    return {"uid": info.st_uid, "gid": info.st_gid, "mode": stat.S_IMODE(info.st_mode)}


def _walk_error(error: OSError) -> None:
    raise ReleaseError("Cannot enumerate directory tree") from error


def _tree(root: Path) -> tuple[dict[str, FileInfo], dict[str, dict[str, int]]]:
    _path(root, "directory")
    files: dict[str, FileInfo] = {}
    directories = {".": _attributes(root.stat())}
    for base, dirs, names in os.walk(root, followlinks=False, onerror=_walk_error):
        for name in dirs:
            path = _path(Path(base) / name, "directory")
            directories[path.relative_to(root).as_posix()] = _attributes(path.stat())
        for name in names:
            path = _path(Path(base) / name, "file")
            info = path.stat()
            attributes = _attributes(info)
            files[path.relative_to(root).as_posix()] = {
                "sha": digest(path), "size": info.st_size,
                "uid": attributes["uid"], "gid": attributes["gid"], "mode": attributes["mode"],
            }
    return files, directories


def inventory(root: Path) -> dict[str, FileInfo]:
    """Hash regular files, preserving mode/uid/gid facts; reject unsafe tree entries."""
    return _tree(root)[0]


def _fingerprint(value: object) -> str:
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def _payload(files: Mapping[str, FileInfo]) -> dict[str, dict[str, str | int]]:
    return {name: {"sha": info["sha"], "size": info["size"]} for name, info in files.items()}


def artifact_digest(files: Mapping[str, FileInfo]) -> str:
    """Bind the completed build to every dist path, byte length and content hash."""
    return _fingerprint(_payload(files))


def read_json(path: Path) -> dict:
    _path(path, "file")
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC)
    try:
        with os.fdopen(fd, "r", encoding="utf-8") as stream:
            value = json.load(stream)
    except (json.JSONDecodeError, UnicodeDecodeError) as error:
        raise ReleaseError(f"Invalid JSON state: {path.name}") from error
    _require(isinstance(value, dict), "Expected a JSON object")
    return value


def _sync_directory(path: Path) -> None:
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def _apply_attributes(fd: int, attributes: Mapping[str, int]) -> None:
    current = os.fstat(fd)
    if (current.st_uid, current.st_gid) != (attributes["uid"], attributes["gid"]):
        os.fchown(fd, attributes["uid"], attributes["gid"])
    os.fchmod(fd, attributes["mode"])


def write_receipt(path: Path, value: dict) -> None:
    """Write only structured state, atomically and durably, outside the public payload."""
    _path(path, "file", missing=True)
    _path(path.parent, "directory")
    fd, temporary = tempfile.mkstemp(prefix=".frontend-receipt-", dir=path.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as stream:
            json.dump(value, stream, sort_keys=True, allow_nan=False)
            stream.write("\n")
            stream.flush()
            os.fsync(stream.fileno())
        _path(path, "file", missing=True)
        os.replace(temporary, path)
        _sync_directory(path.parent)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def _copy_file(source: Path, destination: Path, info: FileInfo) -> None:
    _path(source, "file")
    _path(destination, "file", missing=True)
    _path(destination.parent, "directory")
    fd, temporary = tempfile.mkstemp(prefix=".frontend-file-", dir=destination.parent)
    try:
        with os.fdopen(fd, "wb") as target:
            origin_fd = os.open(source, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC)
            result, size = hashlib.sha256(), 0
            with os.fdopen(origin_fd, "rb") as origin:
                for chunk in iter(lambda: origin.read(1024 * 1024), b""):
                    target.write(chunk)
                    result.update(chunk)
                    size += len(chunk)
            _require(result.hexdigest() == info["sha"] and size == info["size"], "Source bytes changed while copying")
            target.flush()
            _apply_attributes(target.fileno(), {key: info[key] for key in ("uid", "gid", "mode")})
            os.fsync(target.fileno())
        _path(destination, "file", missing=True)
        os.replace(temporary, destination)
        _sync_directory(destination.parent)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def _make_directories(root: Path, directories: Mapping[str, Mapping[str, int]]) -> None:
    for name in sorted(directories, key=lambda value: len(PurePosixPath(value).parts)):
        destination = _path(root / name, "directory", missing=True)
        if not destination.exists():
            destination.mkdir(mode=0o700)
            _sync_directory(destination.parent)


def _directory_attributes(root: Path, directories: Mapping[str, Mapping[str, int]]) -> None:
    for name in sorted(directories, key=lambda value: len(PurePosixPath(value).parts), reverse=True):
        path = _path(root / name, "directory")
        fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
        try:
            _apply_attributes(fd, directories[name])
            os.fsync(fd)
        finally:
            os.close(fd)


def _snapshot(live: Path, backup: Path, files: Mapping[str, FileInfo], directories: Mapping[str, Mapping[str, int]]) -> None:
    backup.mkdir(mode=0o700)
    _make_directories(backup, directories)
    for name in sorted(files):
        _copy_file(live / name, backup / name, files[name])
    _directory_attributes(backup, directories)
    _require(_fingerprint(_tree(backup)) == _fingerprint((files, directories)), "Snapshot contents or ownership/modes differ")
    _sync_directory(backup.parent)


def _budget(live: Path, release: Path, snapshot_bytes: int, publish_bytes: int) -> None:
    budgets: dict[int, tuple[Path, int]] = {}
    for path, amount in ((live, publish_bytes), (release, snapshot_bytes)):
        device = path.stat().st_dev
        previous = budgets.get(device)
        budgets[device] = (path, amount + (previous[1] if previous else 0))
    for path, amount in budgets.values():
        _require(shutil.disk_usage(path).free >= amount + MIN_FREE_BYTES, "Insufficient space for copies and the release reserve")


class Page(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.builds: list[str | None] = []
        self.assets: list[str] = []
        self.modules: list[str] = []

    def handle_starttag(self, tag: str, attributes: list[tuple[str, str | None]]) -> None:
        attrs = dict(attributes)
        if tag == "meta" and attrs.get("name") == "rox-bundle-build":
            self.builds.append(attrs.get("content"))
        if tag == "script" and attrs.get("src"):
            self.assets.append(attrs["src"])
            if attrs.get("type") == "module":
                self.modules.append(attrs["src"])
        if tag == "link" and (attrs.get("href") or "").startswith("/app/"):
            self.assets.append(attrs["href"])


def _validate_artifact(source: Path, sha: str, tree: str, files: Mapping[str, FileInfo], origin: str) -> dict:
    record = read_json(source.parent / "frontend-build.json")
    _require(record.get("gitSha") == sha and record.get("gitTree") == tree
             and type(record.get("exitCode")) is int and record["exitCode"] == 0, "Successful build identity is missing or differs")
    _require(record.get("origin") == origin, "Build origin differs from the release target")
    _require(record.get("artifactDigest") == artifact_digest(files), "Artifact differs from the completed build")
    dist = source / "apps/web/dist"
    for name in (*METADATA_FILES, "rox-mark.png", "approx-mark.png"):
        _require(name in files and files[name]["size"] > 0, f"Required artifact is absent: {name}")
    manifest = read_json(dist / "bundle-manifest.json")
    version = read_json(source / "apps/web/package.json").get("version")
    _require(isinstance(version, str) and version, "Source package version is absent")
    _require(manifest.get("gitSha") == sha and manifest.get("appVersion") == version, "Artifact manifest does not match the source")
    short = _source_git(source, "rev-parse", "--short", "HEAD")
    _require((dist / "semver.txt").read_text().strip() == f"{version}+{short}", "Semver differs from the source")
    build = manifest.get("bundleBuild")
    _require(type(build) is int and 0 <= build <= 2**53 - 1, "Invalid bundle build number")
    page = Page()
    page.feed((dist / "index.html").read_text())
    _require(page.builds == [str(build)] and page.modules, "HTML entrypoint/build marker differs from the manifest")
    for url in page.assets:
        parsed = urlsplit(url)
        _require(not parsed.scheme and not parsed.netloc and not parsed.query and not parsed.fragment
                 and parsed.path.startswith("/app/"), "Unexpected artifact asset origin")
        relative = unquote(parsed.path[len("/app/"):])
        _require(relative in files and files[relative]["size"] > 0, "HTML references a missing asset")
    wasm = [name for name in files if re.fullmatch(r"assets/cache_wasm_bg-[\w-]+\.wasm", name)]
    all_wasm = [name for name in files if PurePosixPath(name).match("cache_wasm_bg*.wasm")]
    _require(len(wasm) == 1 and all_wasm == wasm, "Expected one hashed production cache Wasm")
    _require(any(re.fullmatch(r"assets/cache_wasm-[\w-]+\.js", name) and info["size"] for name, info in files.items()), "Hashed cache JS is absent")
    with (dist / wasm[0]).open("rb") as binary:
        _require(binary.read(8) == b"\0asm\1\0\0\0", "Invalid cache Wasm header")
    _require(files["rox-mark.png"]["sha"] == files["approx-mark.png"]["sha"], "Icon alias differs")
    return {"gitSha": sha, "bundleBuild": build, "appVersion": version}


def _target_identity(target: ReleaseTarget) -> dict[str, str]:
    return {"live": str(target.live), "container": target.container, "mount": target.mount, "origin": target.origin}


def _timestamp() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="milliseconds")


def validate_live_predecessor(target: ReleaseTarget, *, allow_release_id: str | None = None,
                              files: Mapping[str, FileInfo] | None = None) -> dict:
    """Reject unfinished prepared publications and torn live index/manifest pairs."""
    sroot = _validate_state_root(target, create=False)
    euid = os.geteuid()
    if sroot.exists():
        for entry in sorted(sroot.iterdir()):
            _path(entry, "directory")
            entry_info = entry.lstat()
            _require(
                entry_info.st_uid == euid and stat.S_IMODE(entry_info.st_mode) == 0o700,
                "Publisher release state directory must be owned by the publisher with mode 0700",
            )
            if entry.name == allow_release_id:
                continue
            rpath = _path(entry / RECEIPT_NAME, "file", missing=True)
            if rpath.exists():
                rinfo = rpath.lstat()
                _require(
                    rinfo.st_uid == euid and (stat.S_IMODE(rinfo.st_mode) & 0o022) == 0,
                    "Publisher receipt has untrusted ownership or mode",
                )
                other = read_json(rpath)
                if other.get("target") == _target_identity(target):
                    _require(
                        other.get("phase") != "prepared",
                        f"Release {entry.name} has an unfinished publication; roll back {entry.name} first",
                    )
    if files is not None:
        _require(all(name in files for name in METADATA_FILES), "Previous frontend metadata is incomplete")
    else:
        for name in METADATA_FILES:
            _path(target.live / name, "file")
    manifest = read_json(target.live / "bundle-manifest.json")
    build = manifest.get("bundleBuild")
    _require(type(build) is int and 0 <= build <= 2**53 - 1, "Previous frontend manifest has an invalid bundle build")
    try:
        html_text = (target.live / "index.html").read_text(encoding="utf-8")
    except UnicodeDecodeError as error:
        raise ReleaseError("Previous frontend index is not valid UTF-8") from error
    page = Page()
    page.feed(html_text)
    _require(
        page.builds == [str(build)],
        "Live index build marker differs from live bundle-manifest.json; roll back interrupted release first",
    )
    return manifest


def predecessor_identity(manifest: Mapping[str, object], files: Mapping[str, FileInfo]) -> dict[str, str | None]:
    """Name the live build by commit, or by its complete content when its label is not a commit."""
    label = manifest.get("gitSha")
    label = label if isinstance(label, str) else None
    commit = label is not None and re.fullmatch(r"[0-9a-f]{7,40}", label) is not None
    return {"kind": "commit" if commit else "content", "gitSha": label, "payloadDigest": artifact_digest(files)}


def _require_predecessor(identity: Mapping[str, object], expected_payload: str | None) -> None:
    """A build that names no commit is accepted only as the exact bytes an operator reviewed."""
    if expected_payload is None:
        _require(identity.get("kind") == "commit",
                 "Live build names no commit; publication requires its reviewed payload SHA-256")
        return
    _require(re.fullmatch(r"[0-9a-f]{64}", expected_payload), "Expected live payload SHA-256 is invalid")
    _require(identity.get("payloadDigest") == expected_payload, "Live payload differs from the reviewed predecessor")


def read_receipt(target: ReleaseTarget, source: Path, sha: str) -> dict:
    sdir = ensure_state_dir(target, source, create=False)
    receipt = read_json(sdir / RECEIPT_NAME)
    _require(type(receipt.get("schema")) is int and receipt["schema"] == 1 and receipt.get("release_id") == source.parent.name
             and receipt.get("gitSha") == sha and receipt.get("sha") == sha
             and receipt.get("target") == _target_identity(target), "Receipt belongs to another release target")
    _require(receipt.get("phase") in ("prepared", "published", "rolled_back"), "Unknown release phase")
    _require(isinstance(receipt.get("gitTree"), str) and re.fullmatch(r"[0-9a-f]{40}", receipt["gitTree"]), "Invalid receipt Git tree")
    _require(isinstance(receipt.get("timings"), dict) and all(
        isinstance(key, str) and type(value) in (int, float) and math.isfinite(value) and value >= 0
        for key, value in receipt["timings"].items()), "Invalid receipt timings")
    for key in ("created_at", "published_at" if receipt["phase"] == "published" else "created_at",
                "rolled_back_at" if receipt["phase"] == "rolled_back" else "created_at"):
        _require(isinstance(receipt.get(key), str), "Invalid receipt timestamp")
        try:
            _require(datetime.fromisoformat(receipt[key]).tzinfo is not None, "Receipt timestamp requires a timezone")
        except ValueError as error:
            raise ReleaseError("Invalid receipt timestamp") from error
    for key in ("old_index", "new_index", "snapshot_digest", "artifact_digest"):
        _require(isinstance(receipt.get(key), str) and re.fullmatch(r"[0-9a-f]{64}", receipt[key]), "Invalid receipt digest")
    _require(isinstance(receipt.get("files"), dict) and isinstance(receipt.get("directories"), dict), "Invalid receipt inventory")
    for name, info in receipt["files"].items():
        _require(isinstance(name, str) and name == PurePosixPath(name).as_posix()
                 and not PurePosixPath(name).is_absolute() and ".." not in PurePosixPath(name).parts and name != ".", "Invalid receipt file path")
        _require(isinstance(info, dict) and re.fullmatch(r"[0-9a-f]{64}", str(info.get("sha", ""))), "Invalid receipt file hash")
        _require(all(type(info.get(key)) is int and info[key] >= 0 for key in ("size", "uid", "gid", "mode"))
                 and info["mode"] <= 0o7777, "Invalid receipt file attributes")
    for name, info in receipt["directories"].items():
        _require(isinstance(name, str) and name == PurePosixPath(name).as_posix()
                 and not PurePosixPath(name).is_absolute() and ".." not in PurePosixPath(name).parts, "Invalid receipt directory path")
        _require(isinstance(info, dict) and all(type(info.get(key)) is int and info[key] >= 0 for key in ("uid", "gid", "mode"))
                 and info["mode"] <= 0o7777, "Invalid receipt directory attributes")
    _require(all(name in receipt["files"] for name in METADATA_FILES), "Receipt metadata is incomplete")
    _require(receipt["files"]["index.html"]["sha"] == receipt["new_index"], "Receipt index identity differs")
    _require(receipt.get("new_files") == {name: info["sha"] for name, info in receipt["files"].items()}
             and _fingerprint(_payload(receipt["files"])) == receipt["artifact_digest"], "Receipt artifact inventory differs")
    _require("." in receipt["directories"] and not set(receipt["files"]).intersection(receipt["directories"]), "Invalid receipt directories")
    for name in (*receipt["files"], *receipt["directories"]):
        _require(PurePosixPath(name).parent.as_posix() in receipt["directories"], "Receipt parent directory is absent")
    return receipt


def _matches(root: Path, files: Mapping[str, FileInfo], directories: Mapping[str, Mapping[str, int]]) -> bool:
    actual_files, actual_dirs = _tree(root)
    return all(actual_files.get(name) == info for name, info in files.items()) and all(actual_dirs.get(name) == info for name, info in directories.items())


def _expected_entries(old: Mapping[str, FileInfo], old_dirs: Mapping[str, dict[str, int]], new: Mapping[str, FileInfo],
                      new_dirs: Mapping[str, dict[str, int]]) -> tuple[dict[str, FileInfo], dict[str, dict[str, int]]]:
    _require(not set(new).intersection(old_dirs) and not set(new_dirs).intersection(old), "File/directory replacement is forbidden")
    files = {}
    for name, info in new.items():
        # The hash in a source map's name covers its script, not the map, so a map may change beside an unchanged script.
        script = name.removesuffix(".map")
        remapped = script != name and script in old and script in new and old[script]["sha"] == new[script]["sha"]
        if name in old and not remapped and re.fullmatch(r".+-[A-Za-z0-9_-]{8}\.(?:js|css|wasm)(?:\.map|\.br)?", name):
            _require(old[name]["sha"] == info["sha"], "An existing hashed asset has different bytes")
        policy = old.get(name, old["index.html"])
        files[name] = {**info, **{key: policy[key] for key in ("uid", "gid", "mode")}}
    directories = {".": old_dirs["."]}
    for name in sorted(set(new_dirs) - {"."}, key=lambda value: len(PurePosixPath(value).parts)):
        directories[name] = old_dirs.get(name, directories[PurePosixPath(name).parent.as_posix()])
    return files, directories


def checked_payload(target: ReleaseTarget, source: Path, sha: str, receipt: dict) -> tuple[Path, dict[str, FileInfo]]:
    """Validate a receipt and its complete served payload while the caller holds release_lock."""
    _require(receipt == read_receipt(target, source, sha), "Publication receipt changed")
    tree = validate_source(source, sha)
    _require(receipt["gitTree"] == tree, "Receipt source tree differs")
    sdir = ensure_state_dir(target, source, create=False)
    backup = sdir / SNAPSHOT_NAME
    old, old_dirs = _tree(backup)
    _require(_fingerprint((old, old_dirs)) == receipt["snapshot_digest"], "Snapshot integrity differs")
    _require(old.get("index.html", {}).get("sha") == receipt["old_index"], "Snapshot index identity differs")
    if receipt["phase"] == "published":
        root = source / "apps/web/dist"
        files, directories = _tree(root)
        manifest = _validate_artifact(source, sha, tree, files, target.origin)
        expected_files, expected_dirs = _expected_entries(old, old_dirs, files, directories)
        _require(artifact_digest(files) == receipt["artifact_digest"] and manifest == receipt.get("manifest")
                 and expected_files == receipt["files"] and expected_dirs == receipt["directories"], "Published artifact differs from receipt")
    else:
        _require(receipt["phase"] == "rolled_back", "Publication is incomplete; inspect or roll back first")
        root, files = backup, old
        expected_files, expected_dirs = old, old_dirs
    _require(_matches(target.live, expected_files, expected_dirs), "Served payload or ownership/modes differ")
    return root, files


def publish(target: ReleaseTarget, source: Path, sha: str, expected_index: str,
            expected_payload: str | None = None) -> dict:
    """Publish only the checked payload; return existing proof for an identical retry."""
    started = time.monotonic()
    with release_lock(target, source):
        tree = validate_source(source, sha)
        _require(re.fullmatch(r"[0-9a-f]{64}", expected_index), "Expected preflight index SHA-256 is required")
        sdir = ensure_state_dir(target, source, create=False)
        backup, receipt_path = sdir / SNAPSHOT_NAME, sdir / RECEIPT_NAME
        receipt = read_receipt(target, source, sha) if receipt_path.exists() else None
        if receipt is not None:
            _require(receipt["phase"] == "published", "Existing release needs inspection or rollback; do not create a second snapshot")
        else:
            _require(not backup.exists(), "Unrecorded snapshot exists; inspect before retry")
        dist = source / "apps/web/dist"
        new, new_dirs = _tree(dist)
        manifest = _validate_artifact(source, sha, tree, new, target.origin)
        payload_digest = artifact_digest(new)
        if receipt is not None:
            _require(receipt.get("gitTree") == tree and receipt["old_index"] == expected_index
                     and receipt["artifact_digest"] == payload_digest and receipt.get("manifest") == manifest
                     and _payload(receipt["files"]) == _payload(new), "Retry differs from the published release")
            # Receipts written before predecessors were recorded are bound by their snapshot digest alone.
            if expected_payload is not None or "predecessor" in receipt:
                _require(isinstance(receipt.get("predecessor"), dict), "Receipt does not record its predecessor")
                _require_predecessor(receipt["predecessor"], expected_payload)
            checked_payload(target, source, sha, receipt)
            return receipt
        old, old_dirs = _tree(target.live)
        _require(all(name in old for name in METADATA_FILES), "Previous frontend metadata is incomplete")
        _require(old["index.html"]["sha"] == expected_index, "Production index changed since preflight")
        live_manifest = validate_live_predecessor(target, allow_release_id=source.parent.name, files=old)
        predecessor = predecessor_identity(live_manifest, old)
        _require_predecessor(predecessor, expected_payload)
        expected_files, expected_dirs = _expected_entries(old, old_dirs, new, new_dirs)
        changed = [name for name in new if old.get(name) != expected_files[name]]
        sroot = state_root(target)
        state_space_target = sroot if sroot.exists() else sroot.parent
        _budget(target.live, state_space_target, sum(info["size"] for info in old.values()),
                sum(new[name]["size"] for name in changed) + sum(new[name]["size"] for name in METADATA_FILES))
        ensure_state_dir(target, source, create=True)
        preflight = time.monotonic()
        _snapshot(target.live, backup, old, old_dirs)
        snapshot_done = time.monotonic()
        receipt = {
            "schema": 1, "release_id": source.parent.name, "gitSha": sha, "sha": sha, "gitTree": tree,
            "phase": "prepared", "created_at": _timestamp(), "target": _target_identity(target),
            "old_index": expected_index, "new_index": new["index.html"]["sha"],
            "artifact_digest": payload_digest, "snapshot_digest": _fingerprint((old, old_dirs)),
            "files": expected_files, "new_files": {name: info["sha"] for name, info in new.items()},
            "directories": expected_dirs, "manifest": manifest, "predecessor": predecessor,
            "timings": {"preflight_seconds": round(preflight - started, 6), "snapshot_seconds": round(snapshot_done - preflight, 6)},
        }
        write_receipt(receipt_path, receipt)
        _require(_fingerprint(_tree(target.live)) == _fingerprint((old, old_dirs)), "Concurrent production change before publication")
        _require(artifact_digest(inventory(dist)) == payload_digest, "Build artifact changed before publication")
        _make_directories(target.live, expected_dirs)
        _directory_attributes(target.live, {name: info for name, info in expected_dirs.items() if name not in old_dirs})
        for name in sorted(set(changed) - set(METADATA_FILES)):
            _copy_file(dist / name, target.live / name, expected_files[name])
        for name in METADATA_FILES:
            _require(digest(target.live / "index.html") == expected_index, "Concurrent production index change")
            _copy_file(dist / name, target.live / name, expected_files[name])
        _require(_matches(target.live, expected_files, expected_dirs), "Published payload or ownership/modes differ")
        receipt["phase"] = "published"
        receipt["published_at"] = _timestamp()
        receipt["timings"]["publish_seconds"] = round(time.monotonic() - snapshot_done, 6)
        write_receipt(receipt_path, receipt)
        return receipt


def rollback(target: ReleaseTarget, source: Path, sha: str) -> dict:
    """Restore this release's verified predecessor, retaining all newer hashed assets."""
    started = time.monotonic()
    with release_lock(target, source):
        tree = validate_source(source, sha)
        receipt = read_receipt(target, source, sha)
        _require(receipt["gitTree"] == tree, "Rollback source tree differs")
        sdir = ensure_state_dir(target, source, create=False)
        backup = sdir / SNAPSHOT_NAME
        old, old_dirs = _tree(backup)
        _require(_fingerprint((old, old_dirs)) == receipt["snapshot_digest"], "Snapshot integrity differs")
        _require(old.get("index.html", {}).get("sha") == receipt["old_index"], "Snapshot index identity differs")
        current, current_dirs = _tree(target.live)
        _require("index.html" in current and current["index.html"]["sha"] in (receipt["old_index"], receipt["new_index"]),
                 "Another frontend version is live; refusing stale rollback")
        if receipt["phase"] == "rolled_back":
            _require(_matches(target.live, old, old_dirs), "Previously restored frontend has changed")
            return receipt
        for name, previous in old.items():
            _require(name not in current_dirs, "Production file was replaced by a directory")
            if name in current:
                _require(current[name] in (previous, receipt["files"].get(name)), "Concurrent production file change")
        for name, previous in old_dirs.items():
            _require(name not in current, "Production directory was replaced by a file")
            _require(name not in current_dirs or current_dirs[name] == previous, "Concurrent production directory change")
        changed = [name for name in old if current.get(name) != old[name]]
        _budget(target.live, sdir, 0, sum(old[name]["size"] for name in changed)
                + sum(old[name]["size"] for name in METADATA_FILES))
        expected_index = current["index.html"]["sha"]
        _make_directories(target.live, old_dirs)
        _directory_attributes(target.live, {name: info for name, info in old_dirs.items() if name not in current_dirs})
        for name in sorted(set(changed) - set(METADATA_FILES)):
            _copy_file(backup / name, target.live / name, old[name])
        for name in METADATA_FILES:
            _require(digest(target.live / "index.html") == expected_index, "Concurrent production index change during rollback")
            _copy_file(backup / name, target.live / name, old[name])
        _require(_matches(target.live, old, old_dirs), "Rollback contents or ownership/modes differ")
        receipt["phase"] = "rolled_back"
        receipt["rolled_back_at"] = _timestamp()
        receipt["timings"]["rollback_seconds"] = round(time.monotonic() - started, 6)
        write_receipt(sdir / RECEIPT_NAME, receipt)
        return receipt
