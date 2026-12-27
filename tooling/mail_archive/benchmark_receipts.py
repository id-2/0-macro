"""Measure the real archive CLI with synthetic, serialized HTTP-shaped replies.

This is a Python client and JSON serialization benchmark, not a running HTTP,
Rust, object-storage or PostgreSQL benchmark. No network requests are made.
"""

import argparse
import hashlib
import json
import os
import platform
import statistics
import subprocess
import sys
import time
import types
import uuid
from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import urlsplit

import archive
import rox_import
from jmap_client import TransferError
from transfer import inventory, json_bytes, source_rows, write_private

BASELINE_COMMIT = "a47dcfcc396cd59b4ef15f74410e9e9c1117af85"
BASELINE_PATH = "tooling/mail_archive/rox_import.py"
BASELINE_SHA256 = "d4661528f998240970ff9093f47bf14f5fb77663b6e16291ca37fc9f80613902"
SCENARIOS = ("success", "first_reply_lost", "all_replies_lost")
FIXED_DATE = "2026-12-15T00:00:00Z"
RAW = (
    b"From: sender@example.invalid\r\nTo: reader@example.invalid\r\n"
    b"Date: Tue, 01 Jan 2019 12:00:00 +0000\r\n"
    b"Subject: Synthetic receipt benchmark\r\n\r\nIdentical original bytes.\r\n"
)


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def load_baseline(path):
    if path is not None:
        source = path.read_bytes()
    else:
        try:
            source = subprocess.check_output(
                ["git", "show", f"{BASELINE_COMMIT}:{BASELINE_PATH}"],
                cwd=Path(__file__).resolve().parents[2],
                stderr=subprocess.PIPE,
            )
        except (OSError, subprocess.CalledProcessError):
            raise RuntimeError(
                "Baseline commit unavailable; pass --baseline with the exact "
                "rox_import.py exported from the documented revision."
            ) from None
    require(
        hashlib.sha256(source).hexdigest() == BASELINE_SHA256,
        "Baseline source SHA-256 differs from the pinned revision.",
    )
    module = types.ModuleType("rox_import_receipts_baseline")
    module.__file__ = str(path) if path is not None else BASELINE_PATH
    exec(compile(source, module.__file__, "exec"), module.__dict__)
    return module


def make_archive(directory, count):
    source = directory / "source"
    source.mkdir()
    for ordinal in range(count):
        (source / f"{ordinal:06}.eml").write_bytes(RAW)
    database = directory / "archive.db"
    ingested = archive.ingest(source, database, "compact-receipt-benchmark-v1")
    require(ingested["ok"] and ingested["new"] == count, "Fixture ingest failed.")

    rows = source_rows(database)
    folders = [f"Archive/{number:02}/" + "x" * 180 for number in range(9)]
    for row in rows:
        row["mailboxes"] = folders.copy()
        row["keywords"] = {"$seen": True}
    manifest = rox_import.manifest_from_rows(
        rows,
        "00000000-0000-4000-8000-000000000001",
        "01941f29-7c00-7000-8000-000000000001",
        FIXED_DATE,
    )
    value = {
        "version": 1,
        "kind": "rox_historical_import",
        "api": "https://mail-benchmark.example.invalid",
        "manifest": manifest,
        "inventory_sha256": archive.digest(json_bytes(inventory(database))),
        "source_rows": rows,
        "created_at": FIXED_DATE,
        "unapplied_keywords": [],
    }
    plan = directory / "plan.json"
    write_private(plan, value)
    # Exercise the ordinary immutable-plan validation outside the timed run.
    value = rox_import.load_plan(plan, database)
    entry_sizes = {len(json_bytes(entry)) for entry in manifest["entries"]}
    require(len(entry_sizes) == 1, "Fixture entries must have equal byte lengths.")
    return database, value, entry_sizes.pop()


class SerializedFixture:
    """Only the transport is replaced; client job/control/item methods are real.

    Full-report assembly counts belong to this response fixture. They do not
    represent repository assemblies inside the Rust implementation.
    """

    def __init__(self, value, compact, scenario):
        self.base = value["api"]
        self.manifest = value["manifest"]
        self.job_path = self.base + "/email/imports/" + self.manifest["id"]
        self.item_url_prefix = self.job_path + "/items/"
        self.item_path_prefix = urlsplit(self.item_url_prefix).path
        self.compact = compact
        self.scenario = scenario
        self.state = "planned"
        self.pending = len(self.manifest["entries"])
        self.items = {}
        for entry in self.manifest["entries"]:
            self.items[entry["key"]] = {
                "entry": entry,
                "state": "pending",
                "message_id": None,
                "thread_id": None,
                "deleted": False,
                "error": None,
            }
        self.originals = {}
        self.fetched_ids = []
        self.operations = {
            name: {
                "calls": 0,
                "request_body_bytes": 0,
                "serialized_response_bytes": 0,
                "delivered_response_bytes": 0,
            }
            for name in ("create", "control", "full_get", "item_get", "put", "eml_get")
        }
        self.full_report_assemblies = 0
        self.full_report_item_visits = 0
        self.compact_receipts = 0
        self.lost_put_replies = 0

    def full_report(self):
        self.full_report_assemblies += 1
        entries = []
        counts = {
            "total": 0,
            "pending": 0,
            "imported": 0,
            "failed": 0,
            "total_bytes": 0,
            "imported_bytes": 0,
        }
        for item in self.items.values():
            self.full_report_item_visits += 1
            entries.append(dict(item))
            counts["total"] += 1
            counts[item["state"]] += 1
            counts["total_bytes"] += item["entry"]["size"]
            if item["state"] == "imported":
                counts["imported_bytes"] += item["entry"]["size"]
        return {
            "id": self.manifest["id"],
            "target_link_id": self.manifest["target_link_id"],
            "state": self.state,
            "entries": entries,
            "counts": counts,
            "fallback_received_at": self.manifest["fallback_received_at"],
            "created_at": FIXED_DATE,
            "updated_at": FIXED_DATE,
        }

    def item_receipt(self, key):
        self.compact_receipts += 1
        return {
            "job_id": self.manifest["id"],
            "target_link_id": self.manifest["target_link_id"],
            "job_state": self.state,
            "item": dict(self.items[key]),
            "updated_at": FIXED_DATE,
        }

    def reply(self, operation, value, body, *, lost=False):
        # Materialize every byte, including replies discarded after commit.
        # Decoding returned JSON prevents sharing mutable server/client state.
        encoded = json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode()
        metric = self.operations[operation]
        metric["calls"] += 1
        metric["request_body_bytes"] += len(body or b"")
        metric["serialized_response_bytes"] += len(encoded)
        if lost:
            self.lost_put_replies += 1
            raise TransferError("transport_failed")
        metric["delivered_response_bytes"] += len(encoded)
        return json.loads(encoded)

    def request(self, method, url, body=None, *, mime="application/json", binary=False):
        if method == "POST" and url == self.base + "/email/imports":
            require(json.loads(body) == self.manifest, "Create changed the manifest.")
            return self.reply("create", self.full_report(), body)
        if method == "POST" and url == self.job_path + "/control":
            require(json.loads(body) == {"action": "start"}, "Unexpected control.")
            require(self.state == "planned", "Unexpected fixture control state.")
            self.state = "running"
            return self.reply("control", self.full_report(), body)
        if method == "GET" and url == self.job_path:
            return self.reply("full_get", self.full_report(), body)
        if url.startswith(self.item_url_prefix):
            target = urlsplit(url)
            key = target.path.removeprefix(self.item_path_prefix)
            require(key in self.items and not target.fragment, "Unknown occurrence requested.")
            if method == "GET":
                require(self.compact and not target.query, "Unexpected keyed item GET.")
                return self.reply("item_get", self.item_receipt(key), body)
            require(method == "PUT", "Unexpected item method.")
            expected_query = "receipt=item" if self.compact else ""
            require(target.query == expected_query, "Unexpected upload receipt query.")
            require(mime == "application/octet-stream", "Unexpected upload MIME.")
            require(body == RAW, "Source bytes changed.")
            item = self.items[key]
            require(self.state == "running", "Upload continued past completion.")
            require(item["state"] == "pending", "An occurrence was uploaded twice.")
            ordinal = len(self.items) - self.pending + 1
            item.update(
                state="imported",
                message_id=str(uuid.UUID(int=ordinal, version=4)),
                thread_id=str(uuid.UUID(int=ordinal + 10000, version=4)),
            )
            self.originals[item["message_id"]] = RAW
            self.pending -= 1
            if self.pending == 0:
                self.state = "completed"
            response = self.item_receipt(key) if self.compact else self.full_report()
            lost = self.scenario == "all_replies_lost" or (
                self.scenario == "first_reply_lost" and ordinal == 1
            )
            return self.reply("put", response, body, lost=lost)
        source_prefix = self.base + "/email/messages/"
        if method == "GET" and url.startswith(source_prefix) and url.endswith("/eml"):
            require(binary, "Original MIME must be downloaded as bytes.")
            message_id = url.removeprefix(source_prefix).removesuffix("/eml")
            require(message_id in self.originals, "Unknown original requested.")
            self.fetched_ids.append(message_id)
            raw = self.originals[message_id]
            metric = self.operations["eml_get"]
            metric["calls"] += 1
            metric["delivered_response_bytes"] += len(raw)
            return raw
        raise RuntimeError("Unexpected fixture request.")


@contextmanager
def count_validators(module):
    counts = {}
    originals = {}
    for name in ("receipt", "item_receipt", "validate_item"):
        if not hasattr(module, name):
            continue
        original = getattr(module, name)
        originals[name] = original
        counts[name] = 0

        def counted(*args, _name=name, _original=original, **kwargs):
            counts[_name] += 1
            return _original(*args, **kwargs)

        setattr(module, name, counted)
    try:
        yield counts
    finally:
        for name, original in originals.items():
            setattr(module, name, original)


def measure(module, database, value, compact, scenario):
    fixture = SerializedFixture(value, compact, scenario)

    class FixtureClient(module.RoxClient):
        def __init__(self):
            self.base = fixture.base

        def request(self, *args, **kwargs):
            return fixture.request(*args, **kwargs)

    with count_validators(module) as validators:
        started = time.perf_counter_ns()
        cpu_started = time.process_time_ns()
        report = module.execute(database, value, FixtureClient())
        cpu_ms = (time.process_time_ns() - cpu_started) / 1_000_000
        wall_ms = (time.perf_counter_ns() - started) / 1_000_000

    count = len(value["manifest"]["entries"])
    lost = 0 if scenario == "success" else (1 if scenario == "first_reply_lost" else count)
    require(report["ok"] and report["state"] == "completed", "Import did not complete.")
    require(report["counts"] == {"verified": count}, "Exact-source verification failed.")
    require(fixture.lost_put_replies == lost, "Wrong lost-reply count.")
    calls = {name: metrics["calls"] for name, metrics in fixture.operations.items()}
    require(calls["create"] == 1 and calls["control"] == 1, "Repeated job boundary.")
    require(calls["put"] == count and calls["eml_get"] == count, "Wrong item I/O count.")
    require(
        fixture.fetched_ids == list(fixture.originals),
        "Verification did not fetch each distinct imported message ID in order.",
    )
    if compact:
        require(calls["full_get"] == 1, "Compact client repeated full-job GET.")
        require(calls["item_get"] == lost, "Compact reconciliation did not stay per-item.")
        require(fixture.full_report_assemblies == 3, "Compact path assembled extra reports.")
        require(fixture.full_report_item_visits == 3 * count, "Full-report work grew.")
        require(validators["receipt"] == 3, "Full validation returned to the item loop.")
        require(validators["item_receipt"] == count, "Item receipts were not validated.")
        require(validators["validate_item"] == 4 * count, "Item validation work grew.")
    else:
        require(calls["full_get"] == lost and calls["item_get"] == 0, "Baseline drifted.")
        require(fixture.full_report_assemblies == count + lost + 2, "Baseline reports drifted.")
        require(validators["receipt"] == 2 * count + 1, "Baseline validator drifted.")

    metadata = [metrics for name, metrics in fixture.operations.items() if name != "eml_get"]
    return {
        "wall_ms": round(wall_ms, 3),
        "process_cpu_ms": round(cpu_ms, 3),
        "serialized_metadata_bytes": sum(m["serialized_response_bytes"] for m in metadata),
        "delivered_metadata_bytes": sum(m["delivered_response_bytes"] for m in metadata),
        "operations": fixture.operations,
        "fixture_full_report_assemblies": fixture.full_report_assemblies,
        "fixture_full_report_item_visits": fixture.full_report_item_visits,
        "fixture_compact_receipts": fixture.compact_receipts,
        "lost_put_replies": fixture.lost_put_replies,
        "actual_validator_calls": validators,
        "verified_report_sha256": archive.digest(json_bytes(report)),
        "operation_assertions_passed": True,
    }


def summarize(samples):
    counters = {key: value for key, value in samples[0].items() if not key.endswith("_ms")}
    for sample in samples[1:]:
        require(
            counters == {key: value for key, value in sample.items() if not key.endswith("_ms")},
            "Operation counts or bytes changed between deterministic repetitions.",
        )
    return {
        **counters,
        "wall_ms_samples": [s["wall_ms"] for s in samples],
        "wall_ms_median": statistics.median(s["wall_ms"] for s in samples),
        "process_cpu_ms_samples": [s["process_cpu_ms"] for s in samples],
        "process_cpu_ms_median": statistics.median(s["process_cpu_ms"] for s in samples),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, help="Exact baseline Python file; SHA-256 verified.")
    parser.add_argument("--output", type=Path, help="JSON result file; defaults to stdout.")
    parser.add_argument("--sizes", type=int, nargs="+", default=[10, 100, 1000])
    parser.add_argument("--scenarios", choices=SCENARIOS, nargs="+", default=list(SCENARIOS))
    parser.add_argument("--repeats", type=int, default=1)
    args = parser.parse_args()
    require(args.repeats > 0, "Repetitions must be positive.")
    require(all(0 < n <= 1000 for n in args.sizes), "Sizes must be between 1 and 1000.")
    baseline = load_baseline(args.baseline)
    runs = []
    with TemporaryDirectory(prefix="mail-receipt-benchmark-") as temporary:
        for count in sorted(set(args.sizes)):
            directory = Path(temporary) / str(count)
            directory.mkdir()
            database, value, entry_bytes = make_archive(directory, count)
            for scenario in dict.fromkeys(args.scenarios):
                samples = {"baseline": [], "compact": []}
                for repetition in range(args.repeats):
                    # Alternating order avoids always giving one path the first run.
                    order = ("baseline", "compact") if repetition % 2 == 0 else ("compact", "baseline")
                    for name in order:
                        result = measure(
                            baseline if name == "baseline" else rox_import,
                            database,
                            value,
                            name == "compact",
                            scenario,
                        )
                        samples[name].append(result)
                        print(
                            f"{count} items, {scenario}, {name}, repetition {repetition + 1}: "
                            f"{result['serialized_metadata_bytes']} serialized bytes, "
                            f"{result['wall_ms']} ms",
                            file=sys.stderr,
                            flush=True,
                        )
                previous, current = (summarize(samples[name]) for name in ("baseline", "compact"))
                require(
                    previous["verified_report_sha256"] == current["verified_report_sha256"],
                    "Baseline and compact clients produced different verified outcomes.",
                )
                runs.append({
                    "occurrences": count,
                    "scenario": scenario,
                    "repetitions": args.repeats,
                    "manifest_json_bytes": len(json_bytes(value["manifest"])),
                    "entry_json_bytes": entry_bytes,
                    "baseline": previous,
                    "compact": current,
                    "derived_from_measured_bytes": {
                        "serialized_reduction_factor": round(
                            previous["serialized_metadata_bytes"] / current["serialized_metadata_bytes"], 6
                        ),
                        "delivered_reduction_factor": round(
                            previous["delivered_metadata_bytes"] / current["delivered_metadata_bytes"], 6
                        ),
                    },
                })

    result = {
        "schema_version": 1,
        "scope": "Actual Python CLI execute/job/control/item methods; in-memory JSON-roundtripped HTTP-shaped replies.",
        "not_measured": ["network", "Rust service", "PostgreSQL", "MIME parsing/storage on server", "production concurrency"],
        "measurement_notes": [
            "Each response is actually serialized. Byte totals are counters, not N-squared formulas.",
            "A lost reply is serialized after commit, discarded before client decoding, then reconciled.",
            "Serialized totals include discarded replies; delivered totals exclude them and exclude original MIME downloads.",
            "Fixture report-assembly counters describe only response generation, not Rust repository internals.",
            "Wall/CPU times include fixture response assembly, JSON encode/decode, validators, SQLite lookup and source hashing.",
            "Fixture/archive setup and initial plan loading are outside timing. Instrumentation is inside timing.",
            "This is a shared host without CPU isolation. One default repetition is not a latency distribution.",
        ],
        "baseline": {"commit": BASELINE_COMMIT, "path": BASELINE_PATH, "source_sha256": BASELINE_SHA256},
        "current_source_sha256": hashlib.sha256(Path(rox_import.__file__).read_bytes()).hexdigest(),
        "harness_source_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        "dependency_sources_sha256": {
            name: hashlib.sha256(Path(__file__).with_name(name).read_bytes()).hexdigest()
            for name in ("archive.py", "transfer.py", "jmap_client.py")
        },
        "environment": {
            "python": sys.version,
            "platform": platform.platform(),
            "cpu_count": os.cpu_count(),
        },
        "fixture": {
            "synthetic": True,
            "network_requests": 0,
            "original_mime_bytes_per_occurrence": len(RAW),
            "original_mime_sha256": archive.digest(RAW),
            "manifest_limit_bytes": rox_import.MANIFEST_LIMIT,
            "same_size_entries": True,
            "folder_paths_per_entry": 9,
            "fixed_timestamp": FIXED_DATE,
        },
        "runs": runs,
        "operation_assertions_passed": True,
    }
    encoded = json.dumps(result, indent=2) + "\n"
    if args.output is None:
        sys.stdout.write(encoded)
    else:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(encoded, encoding="utf-8")


if __name__ == "__main__":
    main()
