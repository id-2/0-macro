"""Suggest only reviewed data links. Neither grants nor suggestions execute code."""

import math
import re
from hashlib import sha256
from collections import defaultdict


# Domain identities prevent a task id being wired to a graph id just because
# both are strings. Pins for these operations live in the catalog projection.
PORTS = {
    ("rox.factory", "board"): ({}, {"tasks[].id": "TaskId"}),
    ("rox.factory", "assign"): ({"taskId": "TaskId"}, {"id": "TaskId"}),
    ("rox.factory", "verdict"): ({"taskId": "TaskId"}, {}),
    ("rox.graph-studio", "list"): ({}, {"graphs[].id": "GraphId"}),
    ("rox.graph-studio", "run"): ({"graphId": "GraphId"}, {"runId": "RunId"}),
    ("rox.graph-studio", "status"): ({"runId": "RunId"}, {}),
    ("rox.evolve", "record"): ({}, {"id": "CandidateId"}),
    ("rox.evolve", "closeout"): ({"candidateId": "CandidateId"}, {}),
    ("rox.autoresearch", "evidence"): ({"studyId": "StudyId"}, {"studyId": "StudyId"}),
    ("rox.autoresearch", "harvest"): ({"studyId": "StudyId"}, {}),
}


def check(ok, message):
    if not ok:
        raise ValueError(message)


def links(index):
    inputs = defaultdict(list)
    outputs = defaultdict(list)
    for key, tool in index.items():
        name, _, op = key
        if (name, op) not in PORTS:
            continue
        check(tool["source"] == "projection", "unreviewed port")
        ins, outs = PORTS[name, op]
        for field, domain in ins.items():
            schema = tool["inputSchema"]
            check(field in schema["required"] and schema["properties"][field]["type"] == "string",
                  "unexpected input")
            inputs[domain].append((key, field))
        for field, domain in outs.items():
            schema = tool["outputSchema"]
            for step in field.split("."):
                prop = step.removesuffix("[]")
                check(prop in schema["required"], "optional output")
                schema = schema["properties"][prop]
                if step.endswith("[]"):
                    check(schema["type"] == "array", "missing list")
                    schema = schema["items"]
            check(schema["type"] == "string", "unexpected output")
            outputs[domain].append((key, field))

    for domain, sources in outputs.items():
        for source, field in sources:
            for target, slot in inputs[domain]:
                if source != target:
                    yield source, target, field, slot, domain


def plans(index, grants):
    edges = defaultdict(list)
    for source, target, field, slot, domain in links(index):
        edges[source].append((target, field, slot, domain))

    def walk(path, bindings):
        for target, field, slot, domain in edges[path[-1]]:
            if target in path:
                continue
            keys = [*path, target]
            wires = [*bindings, {"read": field, "chooseOne": "[]" in field,
                                 "supply": slot, "domain": domain,
                                 "where": {"valid": True, "issues": []} if domain == "GraphId" else {},
                                 "validate": index[target]["inputSchema"]["properties"][slot]}]
            required = {cap for k in keys for cap in index[k]["requires"]}
            steps = []
            for i, k in enumerate(keys):
                tool = index[k]
                schema = tool["inputSchema"]
                bound = wires[i - 1]["supply"] if i else None
                missing = [p for p in schema.get("required", []) if p != bound]
                effect = tool["hint"] != "readonly"
                only_reads = all(cap.endswith(".read") for cap in tool["requires"])
                steps.append({"key": k, "release": tool["releaseHash"],
                              "effectWithReadScopesOnly": effect and only_reads,
                              "needs": {p: schema["properties"][p] for p in missing},
                              "confirmEffect": effect})
            yield {"steps": steps, "bindings": wires,
                   "missingGrants": sorted(required - grants), "previewOnly": True}
            yield from walk(keys, wires)

    return [p for k in sorted(index) for p in walk([k], [])]


def identifier(value):
    check(isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,95}", value),
          "invalid opaque identifier")
    return value


def gaps(index, requests):
    """Rank coverage by single remaining blocker. A partial match never counts."""
    check(isinstance(requests, list), "expected requests")
    applications = {}
    organizations = defaultdict(set)
    for row in requests:
        check(isinstance(row, dict) and set(row) == {"app", "org", "needs"}, "invalid request")
        app = identifier(row["app"])
        check(isinstance(row["needs"], list) and row["needs"], "expected nonempty needs")
        keys = set()
        for key in row["needs"]:
            check(isinstance(key, list) and len(key) == 3, "expected [package, version, operation]")
            keys.add(tuple(map(identifier, key)))
        check(applications.setdefault(app, keys) == keys, "conflicting app requirements")
        organizations[app].add(identifier(row["org"]))

    coverage = defaultdict(set)
    single = defaultdict(set)
    for app, keys in applications.items():
        blockers = {k for k in keys if k not in index or not index[k]["outputSchema"]}
        for key in blockers:
            coverage[key].add(app)
            if len(blockers) == 1:
                single[key].add(app)

    ranked = []
    for key, blocked in coverage.items():
        unlocked = single[key]
        kind = "output-contract" if key in index else "new-operation"
        if key not in index and any((k[0], k[2]) == (key[0], key[2]) for k in index):
            kind = "version-review"
        ranked.append({
            "key": key, "kind": kind, "blockedApps": sorted(blocked),
            "study": "gap-" + sha256("/".join(key).encode()).hexdigest(),
            "soleBlockerFor": sorted(unlocked),
            "organizations": len({o for app in unlocked for o in organizations[app]}),
            "draft": {"inputSchema": index[key]["inputSchema"] if key in index else None,
                      "outputSchema": None, "implementation": None, "reviewRequired": True},
        })
    return sorted(ranked, key=lambda r: (-len(r["soleBlockerFor"]), -r["organizations"],
                                        -len(r["blockedApps"]), r["key"]))


FIELDS = ("promise", "quote", "deadline", "draft")


def template(fields, lead):
    check(len(fields) == len(FIELDS) and set(fields) == set(FIELDS), "invalid field order")
    check(type(lead) is int and lead in (15, 60, 1440), "invalid reminder")
    return {"kind": "rox.commitment", "version": 1, "fields": list(fields), "leadMinutes": lead}


def validate(schema, data):
    """Check the closed JSON Schema subset used by the pinned example ports."""
    allowed = {"properties", "additionalProperties", "type", "items", "required",
               "minLength", "maxLength", "minimum", "maximum", "enum"}
    check(not set(schema) - allowed, "unsupported validation keyword")
    if "enum" in schema:
        check(isinstance(data, str) and data in schema["enum"], "invalid enum")
        if "type" not in schema:
            return
    kind = schema["type"]
    if kind == ["string", "null"]:
        if data is None:
            return
        kind = "string"
    if kind == "object":
        check(isinstance(data, dict), "expected object")
        props = schema.get("properties", {})
        check(set(schema.get("required", [])) <= data.keys(), "missing field")
        if schema.get("additionalProperties") is False:
            check(data.keys() <= props.keys(), "unexpected field")
        for name in data.keys() & props.keys():
            validate(props[name], data[name])
    elif kind == "array":
        check(isinstance(data, list), "expected array")
        for item in data:
            validate(schema["items"], item)
    elif kind == "string":
        check(isinstance(data, str) and
              schema.get("minLength", 0) <= len(data) <= schema.get("maxLength", math.inf),
              "invalid string")
    elif kind == "boolean":
        check(type(data) is bool, "expected boolean")
    elif kind in ("number", "integer"):
        check(type(data) is int or (kind == "number" and type(data) is float and math.isfinite(data)),
              "invalid number")
        check(schema.get("minimum", -math.inf) <= data <= schema.get("maximum", math.inf),
              "number outside range")
    else:
        raise ValueError("unsupported type")


def bind(index, request, grants):
    """Map one local example result to a proposed call. Never invoke it."""
    check(isinstance(request, dict) and
          set(request) == {"from", "to", "result", "select", "inputs"}, "unexpected binding")
    pair = [list(map(identifier, request[side])) for side in ("from", "to")]
    matches = [p for p in plans(index, grants)
               if [list(step["key"]) for step in p["steps"]] == pair]
    check(len(matches) == 1, "no reviewed binding")
    plan = matches[0]
    check(not plan["missingGrants"], "missing declared grants")
    wire, = plan["bindings"]
    payload = request["result"]
    validate(index[tuple(pair[0])]["outputSchema"], payload)
    selector = request["select"]
    if wire["chooseOne"]:
        collection, field = wire["read"].split("[].")
        check(isinstance(selector, str) and selector, "choose one source id")
        rows = [row for row in payload[collection] if row[field] == selector]
        check(len(rows) == 1, "missing or ambiguous source id")
        check(all(rows[0][k] == v for k, v in wire["where"].items()), "ineligible selection")
        value = rows[0][field]
    else:
        check(selector is None, "unexpected selector")
        value = payload[wire["read"]]
    check(value.strip(), "empty source identifier")
    inputs = request["inputs"]
    check(isinstance(inputs, dict) and wire["supply"] not in inputs, "duplicate or invalid inputs")
    proposed = {**inputs, wire["supply"]: value}
    validate(index[tuple(pair[1])]["inputSchema"], proposed)
    return {"plan": plan, "proposedInput": proposed, "authorized": False}
