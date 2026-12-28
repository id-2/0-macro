"""Offline component inventory and compatibility experiments."""

import argparse
import json
import sys
from pathlib import Path

from planner import FIELDS, bind, check, gaps, plans, template, validate
from registry import decode, read_catalog, shadow, tool_index, trial


def rejects(fn, *args):
    try:
        fn(*args)
    except ValueError:
        return
    raise ValueError(f"unexpected acceptance by {fn.__name__}")


def verify(index):
    metrics = trial(index)
    tools = list(index.values())
    keys = list(index)
    rejects(tool_index, tools + tools[:1])
    rejects(decode, '{"field":1,"field":2}')
    control = dict(index)
    control[keys[0]] = tools[-1]
    unknown = ("example", "1", "missing")
    for candidate, drift in [(index, []), (control, keys[:1])]:
        result, failures = shadow(tools, candidate, [*keys, unknown])
        check(result == [*tools, None] and failures == drift, "shadow comparison")

    candidates = plans(index, {"tasks.read"})
    by_name = {tuple(step["key"][2] for step in plan["steps"]): plan for plan in candidates}
    route = by_name["board", "assign"]
    check(route["missingGrants"] == ["tasks.write"] and
          route["bindings"][0]["chooseOne"] and "role" in route["steps"][1]["needs"],
          "assignment prerequisites lost")
    graph = by_name["list", "run", "status"]
    check(graph["steps"][1]["confirmEffect"], "read scope must not imply a read-only operation")
    check(("board", "run") not in by_name, "unrelated string identifiers")
    check(graph["steps"][1]["effectWithReadScopesOnly"], "suspicious read scopes lost")
    row = {"id": "g", "name": "demo", "edgeCount": 0, "nodeCount": 1, "valid": True, "issues": []}
    request = {"from": graph["steps"][0]["key"], "to": graph["steps"][1]["key"],
               "select": "g", "inputs": {}, "result": {"graphs": [row]}}
    grants = {"sessions.read"}
    check(bind(index, request, grants)["proposedInput"] == {"graphId": "g"}, "wrong binding")
    rejects(bind, index, request, set())
    rejects(bind, index, dict(request, inputs={"graphId": "other"}), grants)
    rejects(bind, index, dict(request, result={"graphs": [row, row]}), grants)
    rejects(bind, index, dict(request, result={"graphs": [dict(row, valid=False)]}), grants)
    inconsistent = dict(row, issues=[{"code": "cycle", "nodeIds": ["n"]}])
    rejects(bind, index, dict(request, result={"graphs": [inconsistent]}), grants)
    rejects(bind, index, dict(request, select=" ", result={"graphs": [dict(row, id=" ")]}), grants)
    evidence = index["rox.autoresearch", "0.1.0", "evidence"]["outputSchema"]
    sample = {"studyId": "study", "paused": False, "baselineValue": 1, "trials": []}
    validate(evidence, sample)
    check(set(sample) == set(evidence["required"]) == set(evidence["properties"]) and
          evidence["properties"]["paused"]["type"] == "boolean", "evidence contract drift")

    board = ["rox.factory", "0.1.0", "board"]
    x = ["example", "1", "extract"]
    y = ["example", "1", "deliver"]
    req = {"org": "team1", "app": "one", "needs": [board, x]}
    ranked = gaps(index, [req, req, dict(req, org="team2"),
                          dict(req, app="two", needs=[x, y])])
    check(len(ranked) == 2 and ranked[0]["soleBlockerFor"] == ["one"] and
          ranked[0]["organizations"] == 2 and not ranked[1]["soleBlockerFor"],
          "demand deduplication")
    rejects(gaps, index, [req, dict(req, needs=[y])])
    rejects(template, ["draft"] * 4, 60)
    rejects(template, FIELDS, 16)
    return {"catalog": metrics["tools"], "outputs": metrics["schemas"],
            "chains": len(candidates), "negativeLookups": metrics["negativeLookups"],
            "shortKeyMismatches": len(metrics["shortKeyMismatches"]),
            "qualifiedMismatches": len(metrics["qualifiedMismatches"]),
            "fallbackVerified": True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    for verb in ("inventory", "trial", "check"):
        commands.add_parser(verb)
    commands.add_parser("plans").add_argument("--grant", action="append", default=[])
    commands.add_parser("gaps").add_argument("file", type=Path)
    binding = commands.add_parser("bind")
    binding.add_argument("file", type=Path)
    binding.add_argument("--grant", action="append", default=[])
    layout = commands.add_parser("template")
    layout.add_argument("--fields", nargs=4, default=FIELDS)
    layout.add_argument("--lead", type=int, default=60)
    args = parser.parse_args()
    if args.command == "template":
        return template(args.fields, args.lead)
    index = read_catalog()
    if args.command == "inventory":
        return list(index.values())
    if args.command == "plans":
        return plans(index, set(args.grant))
    if args.command == "bind":
        return bind(index, decode(args.file.read_bytes()), set(args.grant))
    if args.command == "gaps":
        return gaps(index, decode(args.file.read_bytes()))
    if args.command == "trial":
        return trial(index)
    return verify(index)


if __name__ == "__main__":
    try:
        print(json.dumps(main(), ensure_ascii=False, indent=2, allow_nan=False))
    except (ValueError, TypeError, OSError, KeyError, StopIteration, RecursionError) as error:
        sys.exit(f"refused: {error}")
