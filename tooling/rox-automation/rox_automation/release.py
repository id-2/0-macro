"""Explicit self-hosted frontend operations; never an intake or merge authorizer."""

from __future__ import annotations

import argparse
from collections.abc import Callable
from contextlib import contextmanager
from datetime import datetime, timezone
import hashlib
from http.client import HTTPException
import json
from pathlib import Path
import re
import secrets
import signal
import sys
import threading
import time
from urllib.error import HTTPError, URLError
from urllib.parse import quote, unquote, urlsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener

from .frontend_release import (
    ReleaseError,
    ReleaseTarget,
    check_container_mount,
    checked_payload,
    digest,
    ensure_state_dir,
    inventory,
    predecessor_identity,
    publish,
    read_json,
    read_receipt,
    release_lock,
    rollback,
    validate_live_predecessor,
    validate_source,
    validate_origin,
    write_receipt,
)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ReleaseError(message)


def load_config(path: Path) -> tuple[ReleaseTarget, str]:
    """Read the one local configuration; no environment-variable fallbacks."""
    return parse_config(read_json(path.absolute()))


def parse_config(data: dict) -> tuple[ReleaseTarget, str]:
    """Validate the same snapshot that the caller bound to its evidence."""
    required_keys = {"live", "releases", "lock", "container", "mount", "origin"}
    optional_keys = {"state"}
    require(isinstance(data, dict) and required_keys <= set(data) <= (required_keys | optional_keys),
            "Configuration keys differ from the documented schema")
    require(all(isinstance(value, str) and value for value in data.values()), "Configuration values must be nonempty strings")
    path_keys = ("live", "releases", "lock", "mount", *(("state",) if "state" in data else ()))
    for key in path_keys:
        value = Path(data[key])
        require(value.is_absolute() and ".." not in value.parts, f"{key} must be an absolute path without traversal")
    require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*", data["container"]), "Invalid proxy container name")
    origin = validate_origin(data["origin"])
    return ReleaseTarget(
        live=Path(data["live"]), releases=Path(data["releases"]),
        lock=Path(data["lock"]), container=data["container"], mount=data["mount"], origin=origin,
        state=Path(data["state"]) if "state" in data else None,
    ), origin


def validate_build_location(target: ReleaseTarget, source: Path) -> None:
    require(source.is_absolute(), "Source must be absolute")
    require(source.name == "source" and source.parent.parent == target.releases, "Source must be releases/<release-id>/source")
    require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}", source.parent.name), "Invalid release ID")
    for path in (target.releases, source.parent, source):
        require(path.is_dir() and path.resolve() == path, "Release directories must exist without symlink ancestors")
    require(not target.releases.is_relative_to(target.live) and not target.live.is_relative_to(target.releases), "Release and serving directories must be separate")


class NoRedirects(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise ReleaseError(f"Verification refused an HTTP {code} redirect")


@contextmanager
def http_deadline(seconds: float):
    """Interrupt HTTP headers and framing too; socket idle timeouts cannot do that."""
    require(threading.current_thread() is threading.main_thread(), "HTTP verification requires the main thread")
    require(0 < seconds <= 60, "Public asset verification deadline exceeded")
    require(signal.getitimer(signal.ITIMER_REAL) == (0.0, 0.0), "HTTP verification refuses an active alarm")
    require(signal.SIGALRM not in signal.pthread_sigmask(signal.SIG_BLOCK, []), "HTTP verification requires an unblocked alarm")
    previous = signal.getsignal(signal.SIGALRM)

    def expired(signum, frame):
        raise ReleaseError("Public asset verification deadline exceeded")

    signal.signal(signal.SIGALRM, expired)
    try:
        signal.setitimer(signal.ITIMER_REAL, seconds)
        yield
    finally:
        try:
            signal.setitimer(signal.ITIMER_REAL, 0)
        finally:
            signal.signal(signal.SIGALRM, previous)


def verification_headers(trace_id: str) -> dict[str, str]:
    """Share the attempt trace, but give every asset and route hop its own span."""
    require(re.fullmatch(r"[0-9a-f]{32}", trace_id) and trace_id != "0" * 32, "Invalid trace ID")
    span = secrets.randbelow(2**64 - 1) + 1
    return {
        "User-Agent": "Rox-Release-QA/1.0",
        "Accept-Encoding": "identity",
        "Cache-Control": "no-cache",
        "traceparent": f"00-{trace_id}-{span:016x}-01",
    }


def fetch_digest(url: str, expected_size: int, content_types: set[str], *,
                 timeout: float = 60, trace_id: str | None = None) -> dict:
    """Read exactly the expected public bytes with normal TLS, no cookies or redirects."""
    with http_deadline(timeout):
        request = Request(url, headers=verification_headers(trace_id or secrets.token_hex(16)))
        opener = build_opener(ProxyHandler({}), NoRedirects())
        deadline = time.monotonic() + timeout
        try:
            with opener.open(request, timeout=min(30, timeout)) as response:
                require(response.status == 200, f"Verification returned HTTP {response.status}")
                require(response.geturl() == url, "Verification response changed its URL")
                content_type = response.headers.get_content_type().lower()
                require(content_type in content_types, f"Unexpected response type: {content_type}")
                require(response.headers.get("Content-Encoding", "identity").lower() == "identity", "Verification requires identity encoding")
                declared = response.headers.get("Content-Length")
                if declared is not None:
                    require(declared.isdecimal() and int(declared) == expected_size, "Response length differs from artifact")
                result, count = hashlib.sha256(), 0
                while count <= expected_size:
                    require(time.monotonic() < deadline, "Public asset verification deadline exceeded")
                    chunk = response.read1(min(1024 * 1024, expected_size - count + 1))
                    require(time.monotonic() < deadline, "Public asset verification deadline exceeded")
                    if not chunk:
                        break
                    count += len(chunk)
                    result.update(chunk)
                require(count == expected_size, "Response body length differs from artifact")
                return {"sha": result.hexdigest(), "size": count, "contentType": content_type}
        except HTTPError as exc:
            raise ReleaseError(f"Verification returned HTTP {exc.code}") from None
        except (URLError, TimeoutError, HTTPException, OSError):
            raise ReleaseError("Public verification could not complete with verified TLS") from None


def selected_assets(root: Path, files: dict) -> dict[str, set[str]]:
    # Use the same parser as publication; HTML fallback with status 200 is not proof.
    from .frontend_release import Page

    page = Page()
    page.feed((root / "index.html").read_text())
    result = {
        "index.html": {"text/html"},
        "bundle-manifest.json": {"application/json"},
        "semver.txt": {"text/plain"},
        "rox-mark.png": {"image/png"},
        "approx-mark.png": {"image/png"},
    }
    for url in page.modules:
        parsed = urlsplit(url)
        path = unquote(parsed.path)
        require(not parsed.scheme and not parsed.netloc and not parsed.query and not parsed.fragment
                and path.startswith("/app/"), "Unexpected entry module URL")
        result[path[len("/app/"):]] = {"application/javascript", "text/javascript"}
    for name in files:
        if re.fullmatch(r"assets/cache_wasm-[\w-]+\.js", name) or name == "wasm/cache_wasm.js":
            result[name] = {"application/javascript", "text/javascript"}
        if re.fullmatch(r"assets/cache_wasm_bg-[\w-]+\.wasm", name) or name == "wasm/cache_wasm_bg.wasm":
            result[name] = {"application/wasm"}
    require(page.modules, "No entry module available to verify")
    require(any(name.endswith(".wasm") for name in result), "No cache Wasm available to verify")
    require(any("cache_wasm" in name and name.endswith(".js") for name in result), "No cache JavaScript available to verify")
    require(all(name in files for name in result), "Verification asset missing")
    return result


def verify(target: ReleaseTarget, source: Path, sha: str, origin: str, *,
           trace_id: str | None = None,
           additional_checks: Callable[[float], None] | None = None) -> dict:
    """Verify public release identity, not authenticated product acceptance."""
    started = time.monotonic()
    trace_id = trace_id or secrets.token_hex(16)
    require(validate_origin(origin) == target.origin, "Verification origin differs from target")
    deadline = started + 300
    with release_lock(target, source, check_mount=False):
        sdir = ensure_state_dir(target, source, create=False)
        verification_path = sdir / "frontend-verification.json"
        attempt = {
            "releaseId": source.parent.name, "sha": sha, "phase": "verified",
            "publicationPhase": None,
            "origin": target.origin, "traceId": trace_id,
            "checkedAt": datetime.now(timezone.utc).isoformat(),
            "acceptance": "public-static-files-only",
        }
        had_prior = verification_path.exists()
        try:
            receipt = read_receipt(target, source, sha)
            phase = receipt.get("phase")
            require(phase in ("published", "rolled_back"), "Publication is incomplete; inspect or roll back first")
            attempt["publicationPhase"] = phase
            ensure_state_dir(target, source, create=True)
            write_receipt(verification_path, {**attempt, "phase": "verifying"})
            had_prior = True
            check_container_mount(target)
            root, files = checked_payload(target, source, sha, receipt)
            expected_index = receipt["new_index" if phase == "published" else "old_index"]
            require(files["index.html"]["sha"] == expected_index, "Verification artifact differs from publication receipt")
            require(digest(target.live / "index.html") == expected_index, "A different index is currently served")
            manifest = read_json(root / "bundle-manifest.json")
            require(phase != "published" or manifest.get("gitSha") == sha, "Verification manifest differs from source")
            checked = {}
            for name, content_types in selected_assets(root, files).items():
                require(time.monotonic() < deadline, "Public verification deadline exceeded")
                require(digest(target.live / name) == files[name]["sha"], "Live files differ from release artifact")
                phase_started = time.monotonic()
                actual = fetch_digest(
                    f"{origin}/app/{quote(name, safe='/.-_')}", files[name]["size"], content_types,
                    timeout=min(60, deadline - phase_started), trace_id=trace_id,
                )
                require(actual["sha"] == files[name]["sha"], f"Public bytes differ for {name}")
                checked[name] = {**actual, "durationMs": round((time.monotonic() - phase_started) * 1000)}
            # Hold the same release lock while the independent QA controller
            # observes its routes. The static receipt retains its original scope.
            if additional_checks is not None and phase == "published":
                additional_checks(deadline)
            require(digest(target.live / "index.html") == expected_index, "Index changed during verification")
            require(time.monotonic() < deadline, "Public verification deadline exceeded")
        except (ReleaseError, OSError, ValueError, KeyError) as exc:
            if had_prior:
                ensure_state_dir(target, source, create=True)
                write_receipt(verification_path, {
                    **attempt, "phase": "verification_failed", "failure": type(exc).__name__,
                    "durationMs": round((time.monotonic() - started) * 1000),
                })
            raise
        result = {
            **attempt, "servedSha": manifest.get("gitSha"), "bundleBuild": manifest.get("bundleBuild"),
            "indexSha256": expected_index, "files": checked,
            "durationMs": round((time.monotonic() - started) * 1000),
        }
        write_receipt(verification_path, result)
        return result


def inspect(target: ReleaseTarget, source: Path, sha: str, live_label: str | None = None) -> dict:
    """Return a guarded preflight identity for an explicit later publish request."""
    with release_lock(target, source):
        validate_source(source, sha)
        files = inventory(target.live)
        manifest = validate_live_predecessor(target, files=files)
        identity = predecessor_identity(manifest, files)
        git_sha = identity["gitSha"]
        require(bool(git_sha) and type(manifest.get("bundleBuild")) is int and 0 < manifest["bundleBuild"] < 2**53,
                "Live manifest lacks an exact release identity")
        if live_label is None:
            require(identity["kind"] == "commit",
                    "Live manifest lacks an exact release identity: its gitSha is a label, not a commit. "
                    "Confirm that build, then name it with --live-label")
        else:
            require(git_sha == live_label, "Live manifest does not carry the named label")
        require(inventory(target.live) == files, "Live files changed during inspection")
        return {
            "phase": "preflight", "sha": sha, "releaseId": source.parent.name,
            "currentIndexSha256": files["index.html"]["sha"],
            "currentPayloadSha256": identity["payloadDigest"],
            "currentIdentity": identity["kind"],
            "currentGitSha": git_sha,
            "exactPredecessorSha": identity["kind"] == "commit" and len(git_sha) == 40,
            "currentBundleBuild": manifest.get("bundleBuild"),
        }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", required=True, type=Path)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("build", "inspect", "publish", "verify", "rollback"):
        command = commands.add_parser(name)
        command.add_argument("--source", required=True, type=Path)
        command.add_argument("--sha", required=True)
        if name == "build":
            command.add_argument("--posthog-key", help="PostHog project key (phc_...); without it the site sends no product events")
            command.add_argument("--posthog-host", help="PostHog ingestion origin; defaults to the US cloud")
        if name == "inspect":
            command.add_argument("--live-label", help="exact manifest gitSha of a confirmed live build that names no commit")
        if name == "publish":
            command.add_argument("--expected-index", required=True)
            command.add_argument("--expected-payload",
                                 help="reviewed currentPayloadSha256; required when the live build names no commit")
    args = parser.parse_args(argv)
    try:
        target, origin = load_config(args.config)
        if args.command == "build":
            from .frontend_build import build

            validate_build_location(target, args.source)
            result = build(args.source, args.sha, origin, args.posthog_key, args.posthog_host)
        elif args.command == "publish":
            result = publish(target, args.source, args.sha, args.expected_index, args.expected_payload)
        elif args.command == "rollback":
            result = rollback(target, args.source, args.sha)
        elif args.command == "inspect":
            result = inspect(target, args.source, args.sha, args.live_label)
        else:
            result = verify(target, args.source, args.sha, origin)
        print(json.dumps({key: result[key] for key in (
            "releaseId", "release_id", "phase", "sha", "gitSha", "servedSha", "bundleBuild", "durationMs", "exitCode",
            "currentIndexSha256", "currentPayloadSha256", "currentIdentity", "currentGitSha",
            "exactPredecessorSha", "currentBundleBuild",
            "origin", "publicationPhase", "acceptance",
        ) if key in result}, sort_keys=True))
        code = result.get("exitCode", 0)
        return code if type(code) is int and 0 <= code <= 255 else 1
    except (ReleaseError, OSError, ValueError, KeyError) as exc:
        # Never serialize a subprocess environment, configuration, or raw response.
        message = str(exc) if isinstance(exc, ReleaseError) else f"Release stopped: {type(exc).__name__}"
        print(json.dumps({"phase": "blocked", "operation": args.command, "error": message}), file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
