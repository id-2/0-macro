"""Evaluate an operator-approved public release. No deployment or settlement authority."""

from __future__ import annotations

import argparse
from contextlib import closing
import json
import os
import pwd
from pathlib import Path
import re
import sqlite3
import stat
import sys
import time

from . import qa_probe, release
from .frontend_release import ReleaseError
from .qa_ledger import Ledger, encoded, fingerprint, require

VERIFIER = "release-qa/v1"
POLICY = {"tenant", "worker_uid", "evaluator_uid", "max_open", "max_running"}
JOB = {"tenant", "attempt", "order", "owner", "revision", "session_id", "release_id",
       "sha", "scenarios", "deadline"}


def token(value):
    require(isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,127}", value),
            "Expected an opaque identifier")
    return value


def _unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs), "Duplicate JSON field")
    return obj


def _private(path: Path, directory=False):
    info = path.lstat()
    expected = stat.S_ISDIR(info.st_mode) if directory else stat.S_ISREG(info.st_mode) and info.st_nlink == 1
    require(expected and info.st_uid == os.geteuid() and not info.st_mode & 0o077,
            "Control paths must be private to the evaluator")


def _read(path):
    _private(path)
    with path.open("rb") as stream:
        raw = stream.read(8_388_609)
    require(len(raw) <= 8_388_608, "Input is too large")
    obj = json.loads(raw, object_pairs_hook=_unique)
    require(isinstance(obj, dict), "Expected a JSON object")
    encoded(obj)  # Also reject non-finite numbers.
    return obj


def load_policy(root):
    require(root.is_absolute() and root.resolve(strict=True) == root, "Use a physical absolute control path")
    _private(root, directory=True)
    policy = _read(root / "policy.json")
    require(policy.keys() == POLICY, "Invalid policy")
    token(policy["tenant"])
    for field in ("evaluator_uid", "worker_uid"):
        require(type(policy[field]) is int and 0 <= policy[field] < 2**32 - 1, "Invalid system identity")
    require(policy["evaluator_uid"] == os.geteuid() and policy["worker_uid"] not in (0, os.geteuid()),
            "Separate worker and evaluator accounts required")
    try:
        pwd.getpwuid(policy["worker_uid"])
    except (KeyError, OverflowError):
        raise ValueError("Worker account unavailable") from None
    for field in ("max_open", "max_running"):
        require(type(policy[field]) is int and 1 <= policy[field] <= 10000, "Invalid capacity")
    return policy


def validate_job(job, policy, key):
    require(job.keys() == JOB and job["attempt"] == key and job["tenant"] == policy["tenant"],
            "Job does not match controller")
    for field in ("owner", "order", "release_id", "attempt"):
        token(job[field])
    require(isinstance(job["session_id"], str)
            and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.:-]{0,127}", job["session_id"]), "Invalid session")
    require(type(job["revision"]) is int and job["revision"] in (1, 2), "Only one retest is allowed")
    require(type(job["deadline"]) is int and 0 < job["deadline"] < 2**53, "Invalid UTC deadline")
    require(isinstance(job["sha"], str) and re.fullmatch(r"[a-f0-9]{40}", job["sha"]), "Invalid revision")
    qa_probe.validate_scenarios(job["scenarios"])


def evaluate(job, target, origin, trace):
    """Only live evidence collected by the verifier under release_lock can count."""
    scenarios = job["scenarios"]
    checks = []
    issues = []
    result = {"verification": None, "checks": checks, "release": "BLOCKED",
              "verifier": VERIFIER, "deadline": job["deadline"]}

    def observe(end):
        for case in scenarios:
            remaining = min(end - time.monotonic(), job["deadline"] - time.time())
            if remaining <= 0:
                break
            checks.append(qa_probe.probe(case, trace_id=trace, timeout=remaining))

    if time.time() >= job["deadline"]:
        return result, [(origin, "deadline")], None
    try:
        proof = release.verify(target, target.releases / job["release_id"] / "source",
                               job["sha"], origin, trace_id=trace, additional_checks=observe)
        require(proof["phase"] == "verified" and proof["publicationPhase"] == "published"
                and proof["sha"] == proof["servedSha"] == job["sha"]
                and proof["releaseId"] == job["release_id"] and proof["origin"] == origin
                and proof["traceId"] == trace
                and proof["acceptance"] == "public-static-files-only" and proof["files"]
                and proof["files"]["index.html"]["sha"] == proof["indexSha256"],
                "Mismatched release verification")
        result["verification"] = {"digest": fingerprint(proof), "index": proof["indexSha256"],
                                  "assets": len(proof["files"]), "duration_ms": proof["durationMs"]}
    except (ReleaseError, KeyError, ValueError, OSError, TypeError):
        proof = None
        issues.append((origin, "unverified_build"))
    if time.time() >= job["deadline"]:
        issues.append((origin, "deadline"))
    if [check["id"] for check in checks] != [case["id"] for case in scenarios]:
        if not issues:
            issues.append((origin, "missing_evidence"))
    blocked = bool(issues)
    for case, check in zip(scenarios, checks):
        verdict = check["verdict"]
        if verdict == "PASS" and check.get("bodySha256") == case["sha256"]:
            continue
        if verdict not in ("HTTP_FAIL", "ROUTE_FAIL", "CONTENT_FAIL"):
            verdict = "BLOCKED"
            blocked = True
        scope = case["url"] if verdict == "ROUTE_FAIL" else case["target"]
        issues.append((scope, verdict))
    if not blocked:
        result["release"] = "FAIL" if issues else "PASS"
    return result, issues, proof


def run(root, ledger, key, target_config, target, origin):
    job = _read(root / f"job-{key}.json")
    validate_job(job, ledger.policy, key)
    suite = fingerprint([VERIFIER, target_config, job["scenarios"]])
    if not ledger.claim(job, suite):
        # A successful replay is historical evidence only. Never release on it.
        return ledger.report(key), 3
    trace = ledger.trace(key)
    result, incidents, proof = evaluate(job, target, origin, trace)
    saved = ledger.finish(key, result, incidents, proof=proof)
    report = ledger.report(key)
    latest = report["attempts"][-1]
    # A second controller may have claimed a retest since finish committed.
    if latest["id"] != key:
        return report, 3
    receipt = latest["receipt"]
    passed = saved and receipt is not None and receipt["release"] == "PASS"
    return report, 0 if passed else 1


def audit(root, ledger, target_config):
    """Check a quiescent restore without expiring reservations or contacting the host."""
    db = ledger.db
    db.execute("BEGIN")
    require([r[0] for r in db.execute("PRAGMA integrity_check")] == ["ok"]
            and db.execute("PRAGMA foreign_key_check").fetchone() is None, "Damaged backup")
    total = pending = priced = proofs = 0
    for row in db.execute("SELECT * FROM attempts ORDER BY id"):
        key = token(row["id"])
        job = _read(root / f"job-{key}.json")
        validate_job(job, ledger.policy, key)
        require(fingerprint(job) == row["request"] and job["order"] == row["order_id"]
                and job["session_id"] == row["session"]
                and all(job[k] == row[k] for k in ("owner", "sha", "revision", "release_id", "deadline"))
                and fingerprint([VERIFIER, target_config, job["scenarios"]]) == row["suite"], "Wrong order")
        receipt, proof = ledger.evidence(row)
        total += 1
        pending += int(receipt is None)
        proofs += int(proof is not None)
        if row["price_hash"] is not None:
            data = _read(root / f"cost-{key}.json")
            require(receipt and data["receipt_digest"] == fingerprint(receipt)
                    and fingerprint(data["cost"]) == row["price_hash"], "Wrong cost envelope")
            ledger.check_price(row, data["cost"])
            priced += 1
        else:
            require(ledger.recorded_price(row) is None, "Unbound price")
    last_event = db.execute("SELECT coalesce(max(sequence),0) FROM events").fetchone()[0]
    return {"tenant": ledger.policy["tenant"], "attempts": total, "pending": pending,
            "metered": priced, "proofs": proofs, "last_event": last_event}


def dispatch(args):
    root = args.control
    policy = load_policy(root)
    target_config = _read(root / "release.json")
    target, origin = release.parse_config(target_config)
    for base in (target.live, target.releases):
        require(not root.is_relative_to(base.resolve()) and not base.resolve().is_relative_to(root),
                "Control files must be separate from served and release directories")
    db = root / "outcomes.sqlite3"
    initialize = args.command == "init"
    if initialize:
        db.touch(mode=0o600, exist_ok=False)
    _private(db)
    readonly = args.command in ("proof", "audit")
    with closing(Ledger(db, policy, initialize=initialize, readonly=readonly)) as ledger:
        if initialize:
            return {"initialized": True, "tenant": policy["tenant"]}, 0
        if args.command == "proof":
            return ledger.proof(token(args.attempt)), 0
        if args.command == "audit":
            return audit(root, ledger, target_config), 0
        if args.command == "status":
            return ledger.status(), 0
        if args.command == "resolve":
            ledger.resolve(args.incident, args.version)
            return ledger.status(), 0
        key = token(args.attempt)
        if args.command == "run":
            return run(root, ledger, key, target_config, target, origin)
        if args.command == "price":
            data = _read(root / f"cost-{key}.json")
            require(data.keys() == {"receipt_digest", "cost"}, "Invalid metering envelope")
            ledger.price(key, data["receipt_digest"], data["cost"])
            output = ledger.report(key)
            return output, 0 if output["economics_ready"] else 4
        return ledger.report(key), 0


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--control", required=True, type=Path)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("run", "report", "price", "proof"):
        commands.add_parser(name).add_argument("attempt")
    commands.add_parser("init")
    commands.add_parser("audit")
    commands.add_parser("status")
    resolve = commands.add_parser("resolve")
    resolve.add_argument("incident")
    resolve.add_argument("version", type=int)
    args = parser.parse_args(argv)
    try:
        result, code = dispatch(args)
    except (OSError, sqlite3.Error, ValueError, ReleaseError, RecursionError, KeyError, TypeError) as error:
        # Input errors may contain paths or private evidence. Only expose the class.
        print(encoded({"error": type(error).__name__, "command": args.command}), file=sys.stderr)
        return 2
    print(encoded(result))
    return code


if __name__ == "__main__":
    sys.exit(main())
