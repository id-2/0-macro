#!/usr/bin/env python3
"""Read-only ROX release eligibility. Run this code from a trusted checkout.

The caller supplies the current ROX base, official upstream pin, and selected OCI
manifest digest from trusted state. Authenticate the verification producer and
obtain the receipt's SHA-256 independently of the applicant and receipt file.
Hashing an applicant's receipt and passing that hash here is not authentication.
No command here verifies freshness of a remote ref or authorizes deployment;
recheck the expected base atomically if publishing the eligible candidate.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess


REPOSITORY = "id-2/0-macro"
ORIGIN = re.compile(
    r"(?:https://github\.com/|git@github\.com:|ssh://git@github\.com/)"
    r"id-2/0-macro(?:\.git)?/?\n",
    re.IGNORECASE | re.ASCII,
)
GIT_OID = re.compile(r"(?:[0-9a-f]{40}|[0-9a-f]{64})")
SHA256 = re.compile(r"[0-9a-f]{64}")
SCHEMA = 1
MAX_JSON_BYTES = 32 * 1024 * 1024
PINS = ("candidate", "tree", "base", "upstream", "artifact")
I18N_FIELDS = ("missing", "stale", "placeholderMismatch")
DATA_PROFILE, IDENTITY_PROFILE, EDGE_PROFILE = (
    f"docker/rox-node/{part}.compose.yml" for part in ("data", "identity", "edge")
)
APP_TEST_SUITES = (
    "src/lib/i18n/i18n.test.ts",
    "src/lib/i18n/i18n-loading.test.ts",
    "src/features/onboarding/views/signup-journey-view.test.tsx",
    "src/features/settings/email-rox-mailbox.test.tsx",
)


def command(*argv, cwd=".", env=None):
    return {"argv": list(argv), "cwd": cwd, "env": env or {}}


def requirement(evidence, *commands, paths=(), fields=(), suites=()):
    return {
        "evidence": evidence,
        "commands": list(commands),
        "paths": list(paths),
        "result_fields": ["status", "exit_code", "evidence_sha256", *fields],
        **({"suites": list(suites), "suite_result_fields": list(TEST_FIELDS)} if suites else {}),
    }


TEST_FIELDS = ("tests_run", "tests_skipped", "tests_failed")
CHECKS = {
    "brand": requirement(
        "Pass the pinned old-brand script with its tracked allowlist.",
        command("bash", "scripts/check-old-brand.sh"),
        paths=("scripts/check-old-brand.sh", "docs/old-brand-allowlist.md"),
    ),
    "i18n_ru": requirement(
        "Record the Russian row from actual command stdout as a JSON array. An exit of zero alone is not sufficient.",
        command("bun", "run", "i18n:status", "--json", cwd="apps/web"),
        paths=(
            "apps/web/package.json",
            "apps/web/scripts/i18n-status.ts",
            "apps/web/src/lib/i18n/locales/en.ts",
            "apps/web/src/lib/i18n/locales/ru.ts",
            "apps/web/src/lib/i18n/locales/translated-from.json",
        ),
        fields=("i18n_status",),
    ),
    "self_host_profile": requirement(
        "Validate the shared data and identity profiles together and the edge profile separately; "
        "use isolated non-production fixtures and do not start services here.",
        command("docker", "compose", "-f", DATA_PROFILE, "-f", IDENTITY_PROFILE, "config", "--quiet"),
        command("docker", "compose", "-f", EDGE_PROFILE, "config", "--quiet"),
        paths=(DATA_PROFILE, IDENTITY_PROFILE, EDGE_PROFILE, "docker/rox-node/Caddyfile"),
    ),
    "self_host_web": requirement(
        "Run the application routing tests, including same-origin and explicit self-host origins.",
        command("bun", "run", "test", "src/lib/core/constant/servers.test.ts", cwd="apps/web"),
        paths=("apps/web/src/lib/core/constant/servers.test.ts",),
        fields=TEST_FIELDS,
    ),
    "self_host_server": requirement(
        "Run the service URL and CORS unit tests with preloaded offline dependencies.",
        command("cargo", "test", "--locked", "--offline", "-p", "rox_service_urls", "-p", "rox_cors", "--lib"),
        paths=("crates/rox_service_urls/src/test.rs", "crates/rox_cors/src/test.rs"),
        fields=TEST_FIELDS,
    ),
    "self_host_auth": requirement(
        "Run the authentication service's self-host origin test; a zero-test run is not a pass.",
        command(
            "cargo", "test", "--locked", "--offline", "-p", "authentication_service", "--lib",
            "config::test::self_host_frontend_origin_must_be_a_bare_https_origin", "--", "--exact",
        ),
        paths=("services/authentication_service/src/config/test.rs",),
        fields=TEST_FIELDS,
    ),
    "app_tests": requirement(
        "Run the targeted i18n, signup and self-host mail tests; report the results of each named suite separately.",
        *(command("bun", "run", "test", suite, cwd="apps/web") for suite in APP_TEST_SUITES),
        paths=tuple(f"apps/web/{suite}" for suite in APP_TEST_SUITES),
        fields=("suites",),
        suites=APP_TEST_SUITES,
    ),
    "app_build": requirement(
        "Build the self-host app with preloaded inputs and no credentials; keep the build evidence.",
        command("bun", "run", "build", cwd="apps/web", env={"VITE_ROX_SELF_HOSTED_ORIGIN": "same-origin"}),
        paths=("apps/web/package.json", "bun.lock"),
    ),
    "image_build": requirement(
        "Build and export the linux/amd64 OCI services bundle without publishing or injecting secrets. "
        "Use a network-isolated builder with preloaded inputs/cache; absent inputs block. "
        "Record the output manifest SHA-256 from the build metadata, not a Docker tag or a tar hash.",
        command(
            "docker", "buildx", "build", "--network=none", "--platform=linux/amd64",
            "--file", "docker/Dockerfile.rox-node", "--target", "services_bundle",
            "--output=type=oci,dest=../rox-services.oci.tar", "--metadata-file=../rox-services.build.json", ".",
        ),
        paths=("docker/Dockerfile.rox-node", "Cargo.lock"),
        fields=("artifact",),
    ),
    "browser_acceptance": requirement(
        "Observe login, session after reload, chat, calendar, agent and email/IMAP on the exact built candidate "
        "in an isolated real browser, without unexpected runtime origins. Static or unit checks do not qualify."
    ),
    "fresh_data": requirement(
        "Boot the exact built candidate on an empty disposable database, apply migrations and exercise the new timer and mailbox."
    ),
    "restored_data": requirement(
        "Exercise migrations and business behavior on an authorized isolated restore, including prior mail consent "
        "and the new timer/IMAP behavior; verify historical migration checksums."
    ),
    "rollback_rehearsal": requirement(
        "Prove backup restoration and rollback of the exact candidate on an isolated environment, including available prior "
        "service and data; do not attempt rollback by downgrading an already-migrated database."
    ),
}
POLICY = {
    "schema": SCHEMA,
    "repository": REPOSITORY,
    "checks": CHECKS,
    "receipt_fields": ["schema", "policy_sha256", "repository", *PINS, "checks"],
    "rules": [
        "Source checks run only in fresh scratch at the exact pinned tree with no credentials or production access.",
        "Manual acceptance uses isolated environments and disposable test identities, never production access.",
        "Every check needs status=passed, integer exit_code=0 and the SHA-256 of independently retained actual evidence.",
        "For manual checks, a trusted verifier records the observed outcome; reports from static scans are not substitutes.",
        "For test checks, report positive tests_run and zero tests_skipped and tests_failed from the actual targeted run.",
        "For app_tests, suites maps every pinned test path relative to apps/web to its own test counts.",
        "The Russian row must occur exactly once, with empty missing, stale and placeholderMismatch arrays.",
        "All SHA-256 values are lowercase 64-digit hex without a prefix; base is the current ROX source commit, not the upstream merge base.",
        "The reviewed candidate's first parent is the expected current ROX commit and its history includes the exact upstream pin.",
    ],
}
POLICY_DIGEST = hashlib.sha256(json.dumps(POLICY, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def object_with_unique_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate JSON key")
        result[key] = value
    return result


def reject_constant(_value):
    raise ValueError("invalid JSON constant")


def load_json(data):
    return json.loads(data.decode("utf-8"), object_pairs_hook=object_with_unique_keys, parse_constant=reject_constant)


def read_regular_file(path):
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as stream:
        info = os.fstat(stream.fileno())
        if not stat.S_ISREG(info.st_mode) or info.st_size > MAX_JSON_BYTES:
            raise ValueError("expected a bounded regular file")
        data = stream.read(MAX_JSON_BYTES + 1)
    if len(data) > MAX_JSON_BYTES:
        raise ValueError("JSON file exceeds limit")
    return data


def issue(gate, reason):
    return {"gate": gate, "reason": reason}


def i18n_blockers(report):
    if not isinstance(report, list):
        return [issue("i18n_ru", "invalid_status_report")]
    russian = [row for row in report if isinstance(row, dict) and row.get("language") == "ru"]
    if len(russian) != 1 or set(russian[0]) != {"language", *I18N_FIELDS}:
        return [issue("i18n_ru", "missing_or_invalid_russian_row")]
    blockers = []
    for field in I18N_FIELDS:
        values = russian[0][field]
        if not isinstance(values, list):
            blockers.append(issue("i18n_ru", f"invalid_{field}"))
        elif values:
            blockers.append({**issue("i18n_ru", field), "count": len(values)})
    return blockers


def matches(pattern, value):
    return isinstance(value, str) and pattern.fullmatch(value) is not None


def exact_zero(value):
    return type(value) is int and value == 0


def test_counts_pass(result):
    return (
        type(result["tests_run"]) is int and result["tests_run"] > 0
        and exact_zero(result["tests_skipped"]) and exact_zero(result["tests_failed"])
    )


def suite_blockers(name, definition, suites):
    if not isinstance(suites, dict):
        return [issue(name, "invalid_suite_results")]
    required = definition["suites"]
    blockers = [issue(name, "unknown_suites")] if suites.keys() - set(required) else []
    for suite in required:
        result = suites.get(suite)
        if suite not in suites:
            reason = "missing_suite"
        elif not isinstance(result, dict) or set(result) != set(definition["suite_result_fields"]):
            reason = "invalid_suite_fields"
        elif not test_counts_pass(result):
            reason = "tests_missing_skipped_or_failed"
        else:
            continue
        blockers.append({**issue(name, reason), "suite": suite})
    return blockers


def receipt_blockers(receipt, pins):
    if not isinstance(receipt, dict) or set(receipt) != set(POLICY["receipt_fields"]):
        return [issue("receipt", "invalid_fields")]
    blockers = []
    if type(receipt["schema"]) is not int or receipt["schema"] != SCHEMA or receipt["policy_sha256"] != POLICY_DIGEST:
        blockers.append(issue("receipt", "policy_mismatch"))
    if receipt["repository"] != REPOSITORY:
        blockers.append(issue("repository", "receipt_repository_mismatch"))
    for pin in PINS:
        if receipt[pin] != pins[pin]:
            blockers.append(issue(pin, "receipt_mismatch"))
    checks = receipt["checks"]
    if not isinstance(checks, dict):
        return [*blockers, issue("receipt", "invalid_checks")]
    if checks.keys() - CHECKS.keys():
        blockers.append(issue("receipt", "unknown_checks"))
    for name, definition in CHECKS.items():
        if name not in checks:
            blockers.append(issue(name, "missing"))
            continue
        check = checks[name]
        if not isinstance(check, dict) or set(check) != set(definition["result_fields"]):
            blockers.append(issue(name, "invalid_result_fields"))
            continue
        if check["status"] != "passed" or not exact_zero(check["exit_code"]):
            blockers.append(issue(name, "not_passed"))
        if not matches(SHA256, check["evidence_sha256"]):
            blockers.append(issue(name, "invalid_evidence_sha256"))
        if "tests_run" in check and not test_counts_pass(check):
            blockers.append(issue(name, "tests_missing_skipped_or_failed"))
        if "suites" in definition:
            blockers.extend(suite_blockers(name, definition, check["suites"]))
        if name == "i18n_ru":
            blockers.extend(i18n_blockers(check["i18n_status"]))
        if name == "image_build" and check["artifact"] != pins["artifact"]:
            blockers.append(issue(name, "artifact_mismatch"))
    return blockers


def git(repo, *args):
    # Read only Git objects and the local origin, without any ambient redirects,
    # process credentials, replace objects, lazy fetch, or candidate commands.
    return subprocess.run(
        ["git", "-C", os.fspath(repo), *args],
        env={
            "PATH": os.defpath,
            "LC_ALL": "C",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_NO_REPLACE_OBJECTS": "1",
            "GIT_GRAFT_FILE": os.devnull,
            "GIT_NO_LAZY_FETCH": "1",
            "GIT_ALLOW_PROTOCOL": "",
            "GIT_TERMINAL_PROMPT": "0",
        },
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=10,
        check=True,
    ).stdout


def repository_blockers(repo, pins):
    try:
        origin = git(repo, "config", "--local", "--get-all", "remote.origin.url")
    except subprocess.CalledProcessError:
        return [issue("repository", "missing_origin_or_git_repository")]
    if not ORIGIN.fullmatch(origin):
        return [issue("repository", "unexpected_origin")]

    try:
        git_format = git(repo, "rev-parse", "--show-object-format").strip()
    except subprocess.CalledProcessError:
        return [issue("repository", "unavailable_object_format")]
    object_length = {"sha1": 40, "sha256": 64}.get(git_format)
    for name in ("candidate", "tree", "base", "upstream"):
        if len(pins[name]) != object_length:
            return [issue(name, "not_a_full_repository_object_id")]

    blockers = []
    for name in ("candidate", "base", "upstream"):
        try:
            kind = git(repo, "cat-file", "-t", pins[name]).strip()
        except subprocess.CalledProcessError:
            kind = None
        if kind != "commit":
            blockers.append(issue(name, "not_an_available_commit"))
    if blockers:
        return blockers

    try:
        parent = git(repo, "rev-parse", "--verify", f"{pins['candidate']}^1").strip()
    except subprocess.CalledProcessError:
        parent = None
    if parent != pins["base"]:
        return [issue("base", "candidate_not_based_on_expected_rox")]

    try:
        git(repo, "merge-base", "--is-ancestor", pins["upstream"], pins["candidate"])
    except subprocess.CalledProcessError as error:
        reason = "not_ancestor_of_candidate" if error.returncode == 1 else "unavailable_candidate_ancestry"
        return [issue("upstream", reason)]

    try:
        tree = git(repo, "rev-parse", "--verify", f"{pins['candidate']}^{{tree}}").strip()
        if tree != pins["tree"]:
            return [issue("tree", "candidate_tree_mismatch")]
        paths = sorted({path for definition in CHECKS.values() for path in definition["paths"]})
        listing = git(repo, "ls-tree", "--full-tree", "-r", "-z", tree, "--", *paths)
    except subprocess.CalledProcessError:
        return [issue("tree", "unavailable_candidate_tree")]
    regular_paths = set()
    for entry in listing.split("\0"):
        if entry.startswith(("100644 blob ", "100755 blob ")):
            regular_paths.add(entry.partition("\t")[2])
    for name, definition in CHECKS.items():
        for path in definition["paths"]:
            if path not in regular_paths:
                blockers.append({**issue(name, "missing_regular_candidate_path"), "path": path})
    return blockers


def validate(args):
    pins = {name: getattr(args, name) for name in PINS}
    blockers = []
    for pin, value in pins.items():
        if not matches(SHA256 if pin == "artifact" else GIT_OID, value):
            blockers.append(issue(pin, "missing_or_invalid_expected_pin"))
    if args.repo is None:
        blockers.append(issue("repository", "missing_expected_repository"))
    if args.receipt is None:
        blockers.append(issue("receipt", "missing_receipt"))
    if not matches(SHA256, args.receipt_sha256):
        blockers.append(issue("receipt", "missing_or_invalid_trusted_sha256"))
    if blockers:
        return blockers
    try:
        data = read_regular_file(args.receipt)
    except (OSError, ValueError):
        return [issue("receipt", "unreadable_receipt")]
    if hashlib.sha256(data).hexdigest() != args.receipt_sha256:
        return [issue("receipt", "trusted_sha256_mismatch")]
    try:
        receipt = load_json(data)
    except (ValueError, RecursionError):
        return [issue("receipt", "invalid_json")]
    blockers = receipt_blockers(receipt, pins)
    if blockers:
        return blockers
    try:
        return repository_blockers(args.repo, pins)
    except (OSError, subprocess.TimeoutExpired):
        return [issue("repository", "git_unavailable")]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    sub.add_parser("plan", help="show the pinned policy without running checks")
    check = sub.add_parser("check", help="check a real i18n JSON report without qualifying a release")
    check.add_argument("--i18n-status", type=Path, required=True)
    verifier = sub.add_parser("validate", help="verify a pinned trusted receipt without executing candidate code")
    verifier.add_argument("--repo", type=Path, help="trusted local object store with the canonical origin")
    verifier.add_argument("--receipt", type=Path, help="path to the verification producer's receipt")
    verifier.add_argument("--receipt-sha256", help="receipt SHA-256 independently authenticated by the caller")
    for pin in PINS:
        verifier.add_argument(f"--{pin}", help=f"independently expected {pin} pin")
    args = parser.parse_args(argv)

    if args.action == "plan":
        print(json.dumps({**POLICY, "policy_sha256": POLICY_DIGEST, "status": "planned", "eligible": False}, indent=2))
        return 0
    if args.action == "check":
        try:
            blockers = i18n_blockers(load_json(read_regular_file(args.i18n_status)))
        except (OSError, ValueError, RecursionError):
            blockers = [issue("i18n_ru", "unreadable_or_invalid_status_report")]
        result = {"status": "blocked" if blockers else "passed", "eligible": False, "blockers": blockers}
    else:
        blockers = validate(args)
        result = {"status": "blocked" if blockers else "eligible", "eligible": not blockers, "blockers": blockers}
        if not blockers:
            result["pins"] = {pin: getattr(args, pin) for pin in PINS}
            result["receipt_sha256"] = args.receipt_sha256
    print(json.dumps({"schema": SCHEMA, "policy_sha256": POLICY_DIGEST, "repository": REPOSITORY, **result}, indent=2))
    return 2 if blockers else 0


if __name__ == "__main__":
    raise SystemExit(main())
