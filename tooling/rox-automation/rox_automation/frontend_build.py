"""Build one detached frontend release without inheriting runtime credentials."""

from __future__ import annotations

from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import re
import shutil
import signal
import stat
import subprocess
import sys
import threading
import time

from .frontend_release import ReleaseError, artifact_digest, digest, inventory, validate_origin, write_receipt


MIN_FREE_BYTES = 3 * 1024**3
MAX_BUILD_SECONDS = 6 * 60 * 60
BOOTSTRAP_PATH = "/nix/var/nix/profiles/default/bin:/usr/bin:/bin"
WASM_RECIPES = (
    "build-cache-wasm", "build-agent-fold-wasm", "build-database-sql-wasm",
    "build-natural-time-wasm", "build-pptx-engine-wasm", "build-docx-engine-wasm",
    "build-fig-engine-wasm", "build-psd-engine-wasm", "build-ai-engine-wasm",
    "build-password-import-wasm",
)
REQUIRED_TOOLS = (
    "bun", "just", "wasm-pack", "wasm-bindgen", "wasm-opt", "rustc", "cargo",
    "rustup", "cc", "c++", "ar", "pkg-config", "cmake", "perl", "node", "git", "bash",
)
COMPILE_VARIABLES = frozenset({
    "LIBCLANG_PATH", "PKG_CONFIG_PATH", "PKG_CONFIG_PATH_FOR_TARGET",
    "OPENSSL_NO_VENDOR", "AWS_LC_SYS_CMAKE_BUILDER", "NIX_CFLAGS_COMPILE", "NIX_LDFLAGS",
})


POSTHOG_HOST = "https://us.i.posthog.com"


class BuildError(ReleaseError):
    def __init__(self, reason: str, exit_code: int = 1):
        super().__init__(reason)
        self.exit_code = exit_code


class _Cancelled(BaseException):
    def __init__(self, signum: int):
        self.exit_code = 128 + signum


def _cancel(signum, _frame):
    raise _Cancelled(signum)


def _no_symlinks(path: Path) -> None:
    try:
        resolved = path.resolve()
    except (OSError, RuntimeError):
        raise BuildError("Invalid release path") from None
    if path.absolute() != resolved:
        raise BuildError("Release paths must not traverse symlinks")


@contextmanager
def _build_lock(releases: Path):
    path = releases / "frontend-build.lock"
    _no_symlinks(path)
    fd = os.open(path, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
    try:
        info = os.fstat(fd)
        if not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid() or info.st_nlink != 1:
            raise BuildError("Unsafe frontend build lock")
        if stat.S_IMODE(info.st_mode) != 0o600:
            raise BuildError("Frontend build lock must have mode 0600")
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise BuildError("Another frontend build is active") from None
        yield
    finally:
        os.close(fd)


def _stop(process: subprocess.Popen) -> None:
    deferred: list[int] = []
    previous: dict[int, object] = {}
    if threading.current_thread() is threading.main_thread():
        def _record(signum: int, _frame: object) -> None:
            deferred.append(signum)

        for sig in (signal.SIGINT, signal.SIGTERM):
            previous[sig] = signal.getsignal(sig)
            signal.signal(sig, _record)
    try:
        try:
            os.killpg(process.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            pass
        # The leader can exit before its children; kill the whole group regardless.
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait(timeout=5)
    finally:
        for sig, handler in previous.items():
            signal.signal(sig, handler)
    if sys.exc_info()[1] is None and deferred:
        first = deferred[0]
        handler = previous.get(first)
        if callable(handler):
            handler(first, None)
        elif handler == signal.SIG_DFL:
            signal.raise_signal(first)


def _run_phase(name, command, cwd, env, logs, phases, deadline, timeout, *, capture=False):
    if shutil.disk_usage(cwd).free < MIN_FREE_BYTES:
        raise BuildError("Less than 3 GiB free before build phase", 75)
    remaining = deadline - time.monotonic()
    if remaining <= 0:
        raise BuildError("Frontend build deadline exceeded", 124)
    phase = {"name": name, "exitCode": 1, "log": f"build-logs/{name}.log"}
    phases.append(phase)
    started = time.monotonic()
    process = None
    try:
        fd = os.open(logs / f"{name}.log", os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
        with os.fdopen(fd, "wb") as log:
            process = subprocess.Popen(
                command, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE if capture else log, stderr=log,
                start_new_session=True, umask=0o077,
            )
            try:
                phase_deadline = min(deadline, started + timeout)
                while True:
                    remaining = phase_deadline - time.monotonic()
                    if remaining <= 0:
                        raise BuildError("Build phase timed out", 124)
                    if shutil.disk_usage(cwd).free < MIN_FREE_BYTES:
                        raise BuildError("Less than 3 GiB free during build phase", 75)
                    try:
                        output, _ = process.communicate(timeout=min(5, remaining))
                        break
                    except subprocess.TimeoutExpired:
                        continue
            except BaseException:
                _stop(process)
                phase["processExitCode"] = process.returncode
                raise
            phase["exitCode"] = process.returncode
            if capture and output:
                log.write(output)
            if process.returncode != 0:
                code = process.returncode
                _stop(process)
                raise BuildError("Build command failed", code)
            try:
                os.killpg(process.pid, 0)
            except ProcessLookupError:
                pass
            else:
                _stop(process)
                raise BuildError("Build command left background processes", 70)
            return output.decode("utf-8") if capture else ""
    except BuildError as exc:
        phase["exitCode"] = exc.exit_code
        raise
    except _Cancelled as exc:
        phase["exitCode"] = exc.exit_code
        raise
    except KeyboardInterrupt:
        phase["exitCode"] = 130
        raise
    except OSError:
        phase["exitCode"] = 127 if process is None else 1
        raise BuildError("Cannot run or record build phase", phase["exitCode"]) from None
    finally:
        phase["durationSeconds"] = round(time.monotonic() - started, 3)


def _source_tree(source, sha, env, logs, phases, deadline, *, before):
    prefix = "before" if before else "after"
    def git(label, *args):
        return _run_phase(
            f"{prefix}-{label}", ["git", "-c", "core.fsmonitor=false", *args],
            source, env, logs, phases, deadline, 60, capture=True,
        ).strip()

    if git("root", "rev-parse", "--show-toplevel") != str(source):
        raise BuildError("Release source is not the worktree root")
    refs = git("refs", "rev-parse", "HEAD", "HEAD^{tree}").splitlines()
    if len(refs) != 2 or refs[0] != sha or not re.fullmatch(r"[0-9a-f]{40}", refs[1]):
        raise BuildError("Release source SHA does not match")
    if git("detached", "rev-parse", "--abbrev-ref", "HEAD") != "HEAD":
        raise BuildError("Release source must have detached HEAD")
    args = ["status", "--porcelain=v1", "--untracked-files=all"]
    if before:
        args.append("--ignored=matching")
    if git("clean", *args):
        raise BuildError("Release source contains changed or unexpected files")
    return refs[1]


def _base_environment(release: Path) -> dict[str, str]:
    release_home = release / "build-home"
    temp = release / "build-tmp"
    release_home.mkdir(mode=0o700)
    temp.mkdir(mode=0o700)
    # This HOME exists only in the explicit child mapping. The parent's
    # environment and credential-bearing home/configuration remain untouched.
    env = {
        "PATH": BOOTSTRAP_PATH, "HOME": str(release_home), "TMPDIR": str(temp),
        "XDG_CONFIG_HOME": str(release_home / "config"), "XDG_CACHE_HOME": str(release_home / "cache"),
        "CARGO_HOME": str(release_home / "cargo"), "RUSTUP_HOME": str(release_home / "rustup"),
        "LC_ALL": "C", "TZ": "UTC", "CI": "1", "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_TERMINAL_PROMPT": "0", "GIT_OPTIONAL_LOCKS": "0",
    }
    cert = Path("/etc/ssl/certs/ca-certificates.crt")
    if cert.is_file():
        env.update({"SSL_CERT_FILE": str(cert), "NIX_SSL_CERT_FILE": str(cert)})
    return env


def _posthog_environment(key: str | None, host: str | None) -> dict[str, str]:
    """The site's PostHog settings. The key ends up in public JavaScript, so
    only a project key is accepted, never a personal one (`phx_`)."""
    if key is None:
        if host is not None:
            raise BuildError("A PostHog host needs a project key")
        return {}
    if not re.fullmatch(r"phc_[A-Za-z0-9]{20,}", key):
        raise BuildError("The PostHog key is not a project key")
    try:
        host = validate_origin(host or POSTHOG_HOST)
    except ReleaseError:
        raise BuildError("The PostHog host is not an https origin") from None
    return {"VITE_POSTHOG_API_KEY": key, "VITE_POSTHOG_HOST": host}


def _build_environment(document: dict, base: dict, source: Path, sha: str, origin: str):
    variables = document.get("variables", {})
    path_value = variables.get("PATH", {}).get("value", "")
    paths = []
    for directory in path_value.split(":"):
        if re.fullmatch(r"/nix/store/[a-z0-9]{32}-[^/:\n]+/(bin|sbin)", directory):
            if Path(directory).is_dir() and directory not in paths:
                paths.append(directory)
    if not paths:
        raise BuildError("Locked Nix environment has no tool paths")
    env = {**base, "PATH": ":".join(paths)}
    tools = {}
    for name in REQUIRED_TOOLS:
        path = shutil.which(name, path=env["PATH"])
        if path is None or not str(Path(path).resolve()).startswith("/nix/store/"):
            raise BuildError(f"Locked Nix environment is missing {name}")
        tools[name] = path
    for name in COMPILE_VARIABLES:
        value = variables.get(name, {}).get("value")
        if isinstance(value, str) and "\x00" not in value and "\n" not in value:
            env[name] = value
    env.update({
        "CC": tools["cc"], "CXX": tools["c++"], "AR": tools["ar"],
        "RUSTC_WRAPPER": "", "CARGO_INCREMENTAL": "0", "CARGO_BUILD_JOBS": "3",
        "CARGO_TARGET_DIR": str(source / "target"), "CMAKE_BUILD_PARALLEL_LEVEL": "3",
        "MAKEFLAGS": "-j3", "RAYON_NUM_THREADS": "3", "GIT_SHA": sha,
        "VITE_LOCAL_BACKEND_ORIGIN": origin, "VITE_LOCAL_STACK": "true",
        "VITE_LOCAL_SERVERS": "ALL", "VITE_LOCAL_ONLY": "true",
        # As in xtask_local's static build. Unset, document edits leave the deployment.
        "VITE_AI_EDITING_WORKER_URL": "/ai-editing",
    })
    return env, tools


def _artifact(source: Path, sha: str) -> dict:
    dist = source / "apps/web/dist"
    for path in (dist, dist / "index.html", dist / "bundle-manifest.json", dist / "rox-mark.png"):
        _no_symlinks(path)
        if not path.exists():
            raise BuildError("Frontend artifact is incomplete")
    manifest_path = dist / "bundle-manifest.json"
    if not manifest_path.is_file() or manifest_path.stat().st_size > 65536:
        raise BuildError("Invalid bundle manifest")
    data = manifest_path.read_bytes()
    manifest = json.loads(data)
    if manifest.get("gitSha") != sha:
        raise BuildError("Bundle manifest SHA does not match")
    build_number = manifest.get("bundleBuild")
    if type(build_number) is not int or build_number <= 0:
        raise BuildError("Bundle manifest has no build number")
    alias = dist / "approx-mark.png"
    _no_symlinks(alias)
    mark = dist / "rox-mark.png"
    if not mark.is_file() or not (dist / "index.html").is_file():
        raise BuildError("Frontend entry point or icon is not a file")
    if alias.exists():
        if not alias.is_file() or digest(alias) != digest(mark):
            raise BuildError("Existing icon alias differs from the release icon")
    else:
        with mark.open("rb") as original, alias.open("xb") as copied:
            shutil.copyfileobj(original, copied)
    return {
        "bundleBuild": build_number, "manifestSha256": digest(manifest_path),
        "artifactDigest": artifact_digest(inventory(dist)),
    }


def build(source: Path, sha: str, origin: str, posthog_key: str | None = None, posthog_host: str | None = None) -> dict:
    """Return and persist a receipt; a nonzero exitCode must stop publication.

    Run in the CLI main thread, once per fresh release directory. This isolates
    child credentials, not filesystem privileges; execute under the build user.
    """
    if not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise BuildError("A full lowercase commit SHA is required")
    source = Path(source).absolute()
    _no_symlinks(source)
    if not source.is_dir() or source.name != "source" or any(c.isspace() for c in str(source)):
        raise BuildError("Expected a release-owned source directory without whitespace")
    origin = validate_origin(origin)
    posthog = _posthog_environment(posthog_key, posthog_host)
    release = source.parent
    for path in (source / "apps/web", source / "flake.lock", source / "bun.lock"):
        _no_symlinks(path)
        if not path.exists():
            raise BuildError("Release source is missing locked build inputs")
    with _build_lock(release.parent):
        for path in (
            release / "frontend-build.json", release / "frontend-build.json.tmp",
            release / "frontend-publish.json", release / "previous-frontend",
            release / "build-logs", release / "build-home", release / "build-tmp",
            source / "apps/web/dist", source / "target", source / "node_modules",
        ):
            if path.exists() or path.is_symlink():
                raise BuildError("Release has existing build or publication state")
        logs = release / "build-logs"
        logs.mkdir(mode=0o700)
        base = _base_environment(release)
        started = time.monotonic()
        deadline = started + MAX_BUILD_SECONDS
        receipt = {
            "schemaVersion": 1, "releaseId": release.name, "sha": sha, "gitSha": sha, "gitTree": None,
            "origin": origin, "posthogHost": posthog.get("VITE_POSTHOG_HOST"),
            "phase": "build_failed", "exitCode": 1, "phases": [],
        }
        previous_handlers = {sig: signal.getsignal(sig) for sig in (signal.SIGINT, signal.SIGTERM)}
        try:
            for sig in previous_handlers:
                signal.signal(sig, _cancel)
            phases = receipt["phases"]
            receipt["gitTree"] = _source_tree(source, sha, base, logs, phases, deadline, before=True)
            raw = _run_phase(
                "nix-environment", ["nix", "--extra-experimental-features", "nix-command flakes",
                    "print-dev-env", "--json", "--no-write-lock-file", "--no-update-lock-file",
                    "--max-jobs", "1", "--cores", "3", ".#default"],
                source, base, logs, phases, deadline, 1800, capture=True,
            )
            env, tools = _build_environment(json.loads(raw), base, source, sha, origin.rstrip("/"))
            env.update(posthog)
            receipt["toolPaths"] = tools
            package = json.loads((source / "apps/web/package.json").read_text()).get("name")
            if not isinstance(package, str) or not re.fullmatch(r"(?:@[a-z0-9._-]+/)?[a-z0-9._-]+", package):
                raise BuildError("Invalid web package name")
            _run_phase("install", [tools["bun"], "install", "--frozen-lockfile", "--filter", package,
                                   "--concurrent-scripts", "3"],
                       source, env, logs, phases, deadline, 900)
            for recipe in WASM_RECIPES:
                _run_phase(recipe, [tools["just"], recipe], source / "apps/web", env,
                           logs, phases, deadline, 3600)
            _run_phase("bundle", [tools["just"], "bundle", "development"], source / "apps/web",
                       env, logs, phases, deadline, 3600)
            tree = _source_tree(source, sha, base, logs, phases, deadline, before=False)
            if tree != receipt["gitTree"]:
                raise BuildError("Source tree changed during the build")
            receipt.update(_artifact(source, sha))
            receipt["exitCode"] = 0
            receipt["phase"] = "built"
        except (_Cancelled, BuildError) as exc:
            receipt["exitCode"] = exc.exit_code
            receipt["failure"] = str(exc) if isinstance(exc, BuildError) else "cancelled"
        except KeyboardInterrupt:
            receipt["exitCode"] = 130
            receipt["failure"] = "interrupted"
        except Exception as exc:
            receipt["failure"] = type(exc).__name__
        finally:
            for sig, handler in previous_handlers.items():
                signal.signal(sig, handler)
        receipt["durationSeconds"] = round(time.monotonic() - started, 3)
        receipt["durationMs"] = round(receipt["durationSeconds"] * 1000)
        if (release / "frontend-build.json").exists():
            raise BuildError("Build receipt appeared during execution")
        write_receipt(release / "frontend-build.json", receipt)
        return receipt
