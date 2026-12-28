"""Read-only catalog projection. No handlers, credentials or remote schemas."""

import hashlib
import json
import re
from collections import Counter
from datetime import datetime
from pathlib import Path
from statistics import median
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parents[2]


def fingerprint(data):
    return hashlib.sha256(data).hexdigest()


def unique_object(pairs):
    result = {}
    for name, value in pairs:
        if name in result:
            raise ValueError(f"duplicate field: {name}")
        result[name] = value
    return result


def decode(data):
    return json.loads(data, object_pairs_hook=unique_object)


def identity(tool):
    return tool["package"], tool["version"], tool["operation"]


def tool_index(tools):
    result = {}
    for tool in tools:
        key = identity(tool)
        if key in result:
            raise ValueError(f"ambiguous operation: {key}")
        result[key] = tool
    return result


def object_type(**fields):
    return {"type": "object", "properties": fields, "required": list(fields),
            "additionalProperties": False}


def array(item):
    return {"type": "array", "items": item}


def choices(*options):
    return {"type": "string", "enum": list(options)}


# Success payloads before transport wrapping. Invalidate on handler or manifest
# changes. These descriptions never change signed releases or grant authority.
def contracts():
    text = {"type": "string"}
    number = {"type": "number"}
    integer = {"type": "integer", "minimum": 0}
    flag = {"type": "boolean"}
    role = choices("planner", "builder", "qa", "designer", "reviewer", "security")
    task = object_type(id=text, title=text, role=role, blocked=flag,
                       blockedReason={"type": ["string", "null"]})
    verdict = object_type(id=text, taskId=text, prRef=text, role=role,
                          outcome=choices("approved", "changes_requested", "blocked"), note=text)
    trial = object_type(id=text, title=text, metricValue=number,
                        verdict=choices("keep", "discard", "revert"), note=text)
    entry = dict(id=text, kind=choices("wiki", "rule"), title=text, summary=text, provenance=text)
    proposal = object_type(**entry, status=choices("pending", "approved", "rejected", "deferred"))
    state = choices("pending", "running", "waiting", "done", "failed")
    run = object_type(runId=text, graphId=text, status=state,
                      steps=array(object_type(nodeId=text, label=text, status=state)))
    graph = object_type(id=text, name=text, nodeCount=integer, edgeCount=integer, valid=flag,
                        issues=array(object_type(code=text, nodeIds=array(text))))
    return {
        "rox.factory": {
            "board": object_type(tasks=array(task), verdicts=array(verdict)),
            "assign": task, "verdict": verdict,
        },
        "rox.autoresearch": {
            "propose": trial,
            "evidence": object_type(studyId=text, baselineValue=number, paused=flag, trials=array(trial)),
            "harvest": object_type(studyId=text, branchName=text, baselineValue=number,
                                   bestValue=number, keptCount=integer, summary=text),
        },
        "rox.evolve": {
            "record": proposal, "closeout": proposal,
            "recall": object_type(query=text, entries=array(object_type(**entry))),
        },
        "rox.graph-studio": {
            "list": object_type(graphs=array(graph)), "run": run, "status": run,
        },
    }


def verify_projection(pin, outputs, manifest, root):
    handler = root / pin["path"]
    if not handler.resolve().is_relative_to(root.resolve()) or handler.is_symlink():
        raise ValueError("invalid handler path")
    encoded = json.dumps(outputs, sort_keys=True, separators=(",", ":")).encode()
    if (fingerprint(handler.read_bytes()) != pin["handler"] or
            fingerprint(manifest) != pin["manifest"] or
            fingerprint(encoded) != pin["outputs"] or
            outputs.keys() != pin["methods"].keys()):
        raise ValueError(f"review changed output contracts before use: {pin['path']}")


def read_catalog(root=ROOT):
    sources = decode(Path(__file__).with_name("sources.json").read_bytes())
    shapes = contracts()
    catalog = decode((root / "extensions/index/index.json").read_bytes())
    tools = []
    packages = set()
    for package in catalog["packages"]:
        name = package["id"]
        if not re.fullmatch(r"[a-z0-9][a-z0-9._-]*", name) or name in packages:
            raise ValueError(f"invalid or duplicate package: {name}")
        packages.add(name)
        latest = max(package["releases"], key=lambda row: datetime.fromisoformat(
            row["publishedAt"].replace("Z", "+00:00")))
        if latest["state"] != "published" or latest["execution"] != "bundled":
            continue
        path = root / "extensions" / name / "rox-extension.json"
        if path.is_symlink() or path.parent.is_symlink():
            raise ValueError("manifest indirection")
        raw = path.read_bytes()
        manifest = decode(raw)
        if manifest["id"] != name or manifest["version"] != latest["version"]:
            raise ValueError(f"release mismatch: {name}")
        if name in shapes:
            pin = sources[name]
            verify_projection(pin, shapes[name], raw, root)
        grants = {g["capability"] for g in manifest.get("permissions", [])}
        for item in manifest["contributions"]:
            if item["kind"] != "agentTool":
                continue
            operation = item["id"]
            if not set(item["requires"]) <= grants:
                raise ValueError(f"undeclared capability: {name}/{operation}")
            schema = shapes.get(name, {}).get(operation)
            source = None
            if "outputSchema" in item:
                source = "manifest"
            elif schema:
                source = "projection"
            tool = {
                "package": name, "version": manifest["version"], "operation": operation,
                "releaseHash": latest["contentHash"], "hint": item["hint"],
                "requires": item["requires"], "inputSchema": item["inputSchema"],
                "outputSchema": item.get("outputSchema", schema), "source": source,
            }
            if source == "projection":
                # Only these reviewed packages follow the toolBoard -> tool_board convention.
                if item["handler"] != "tool" + operation.capitalize():
                    raise ValueError(f"review handler mapping: {name}/{operation}")
                tool["handler"] = item["handler"]
                tool["definition"] = {
                    "key": f"{pin['path']}#fn:impl {pin['receiver']}::tool_{operation}",
                    "sourceHash": pin["methods"][operation],
                    "manifestHash": pin["manifest"],
                }
            tools.append(tool)
    index = tool_index(tools)
    projected = {(t["package"], t["operation"]) for t in tools if t["source"] == "projection"}
    expected = {(p, op) for p, ops in shapes.items() for op in ops}
    if projected != expected:
        raise ValueError("reconcile missing or superseded projections with sources.json")
    return index


def trial(index):
    """Compare two indexes with an independent linear search. No real tool calls."""
    tools = list(index.values())
    keys = list(index)

    def scan():
        return [next(t for t in tools if identity(t) == k) for k in keys]

    def lookup():
        return [index[k] for k in keys]

    expected = scan()
    # Intentional negative control, never used to resolve a real operation.
    bare = {t["operation"]: t for t in tools}
    short_errors = [k for k, t in zip(keys, expected, strict=True) if bare[k[2]] != t]
    full_errors = [k for k, t in zip(keys, expected, strict=True) if index[k] != t]
    misses = [(name, version + "!", op) for name, version, op in keys]
    if any(k in index for k in misses) or full_errors or not tools:
        raise ValueError("qualified index failed equivalence")

    # Exclude construction and alternate order over complete warm batches.
    samples = {"linear": [], "qualified": []}
    for i in range(12):
        order = [("linear", scan), ("qualified", lookup)]
        if i % 2:
            order.reverse()
        for label, fn in order:
            start = perf_counter_ns()
            actual = fn()
            duration = perf_counter_ns() - start
            if actual != expected:
                raise ValueError("result drift during measurement")
            if i >= 2:
                samples[label].append(duration)
    names = Counter(t["operation"] for t in tools)
    return {
        "tools": len(tools), "packagesWithTools": len({k[0] for k in keys}),
        "reusedNames": {k: n for k, n in names.items() if n > 1},
        "shortKeyMismatches": short_errors, "qualifiedMismatches": full_errors,
        "negativeLookups": len(misses),
        "schemas": dict(Counter(t["source"] or "unknown" for t in tools)),
        "batchNs": samples, "medianBatchNs": {k: median(v) for k, v in samples.items()},
        "scope": "local lookup only", "releaseApproved": False,
    }


def shadow(tools, candidate, queries):
    """Offline differential replay. Drop the candidate for the rest of a batch on drift."""
    active = True
    mismatches = []
    results = []
    for key in queries:
        expected = next((t for t in tools if identity(t) == key), None)
        if active and candidate.get(key) != expected:
            active = False
            mismatches.append(key)
        # Always return the reference, even on the mismatch that trips fallback.
        results.append(expected)
    return results, mismatches
