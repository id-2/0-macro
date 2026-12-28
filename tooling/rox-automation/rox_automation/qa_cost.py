"""Reconcile a trusted rox.work-cost cost-status export with non-model costs."""

from __future__ import annotations

import re
from decimal import Decimal

# The ledger and its JSON consumers must both be able to represent every micro.
_MAX = 2**53 - 1
_U64 = 2**64 - 1
_DIRECT = ("compute_micros", "browser_micros", "other_micros")
_REPORT = {
    "sessionId", "pricingVersion", "currency", "displayCurrency", "exchangeRate",
    "steps", "sessionTotalUsd", "children", "familyTotalUsd", "familyTotalDisplay",
    "cacheSplit", "partial", "calls", "budget",
}
_CALL = {
    "callId", "sessionId", "stepIndex", "model", "tokens", "costUsd", "cacheReadUsd",
    "cacheWriteUsd", "unpriced", "unpricedReason",
}


def _natural(value: object, maximum: int = _MAX) -> bool:
    return type(value) is int and 0 <= value <= maximum


def _identifier(value: object) -> bool:
    return isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.:-]{0,127}", value) is not None


def _micros(value: object) -> int | None:
    # Rust rounds each USD charge to six digits. Never round an invalid input into range.
    if type(value) not in (float, int) or not 0 <= value <= _MAX:
        return None
    scaled = Decimal(str(value)) * 1_000_000
    if scaled > _MAX or scaled != int(scaled):
        return None
    return int(scaled)


def _valid_metadata(report: dict) -> bool:
    rate = report.get("exchangeRate")
    budget = report.get("budget")
    if budget is not None and not (
        isinstance(budget, dict)
        and budget.keys() == {"capUsd", "spentUsd", "ratio", "alert"}
        and all(_micros(budget[key]) is not None for key in ("capUsd", "spentUsd", "ratio"))
        and budget["alert"] in ("none", "near", "over")
    ):
        return False
    return (
        report.keys() == _REPORT
        and _natural(report["pricingVersion"], _U64)
        and _identifier(report["displayCurrency"])
        and type(rate) in (float, int) and 0 < rate <= _MAX
        and _micros(report["familyTotalDisplay"]) is not None
    )


def _matches(rows: object, key: str, expected: dict) -> bool:
    if not isinstance(rows, list) or len(rows) != len(expected):
        return False
    seen = set()
    for row in rows:
        if not isinstance(row, dict) or row.keys() != {key, "costUsd", "unpricedCalls"}:
            return False
        index = row[key]
        valid = _identifier(index) if key == "sessionId" else _natural(index, 2**32 - 1)
        if not valid or index in seen or not _natural(row["unpricedCalls"]):
            return False
        if expected.get(index) != (_micros(row["costUsd"]), row["unpricedCalls"]):
            return False
        seen.add(index)
    return True


def _model_cost(report: object, session: str, reasons: set[str], call_ids: set[str]) -> int:
    if not isinstance(report, dict) or not isinstance(report.get("calls"), list) or not report["calls"]:
        reasons.add("missing_work_cost")
        return 0
    if not _identifier(session) or report.get("sessionId") != session or report.get("currency") != "USD":
        reasons.add("work_cost_scope")
        return 0
    if not _valid_metadata(report):
        reasons.add("invalid_work_cost")
    if report.get("partial") is not False:
        reasons.add("partial_work_cost")

    # Rebuild the two disjoint projections used by work_cost/report.rs. A child's
    # cost is already in the family total. Retain known charges on partial reads.
    steps, children = {}, {}
    read = write = 0
    for call in report["calls"]:
        if not isinstance(call, dict) or not _identifier(call.get("callId")):
            reasons.add("invalid_call")
            continue
        if call["callId"] in call_ids:
            reasons.add("duplicate_call")
            continue
        call_ids.add(call["callId"])
        owner, index = call.get("sessionId"), call.get("stepIndex")
        if not _identifier(owner) or not _natural(index, 2**32 - 1):
            reasons.add("invalid_call")
            continue
        tokens = call.get("tokens")
        cache_read = _micros(call.get("cacheReadUsd"))
        cache_write = _micros(call.get("cacheWriteUsd"))
        if (
            call.keys() != _CALL or not isinstance(call["model"], str) or not call["model"].strip()
            or not isinstance(tokens, dict) or tokens.keys() != {"input", "output", "cacheRead", "cacheWrite"}
            or not all(_natural(value, _U64) for value in tokens.values())
            or cache_read is None or cache_write is None
            or (cache_read and not tokens["cacheRead"]) or (cache_write and not tokens["cacheWrite"])
        ):
            reasons.add("invalid_call")
        read += cache_read or 0
        write += cache_write or 0
        amount = _micros(call.get("costUsd"))
        unknown = call.get("unpriced") is not False or call.get("unpricedReason") is not None or amount is None
        if unknown:
            reasons.add("unpriced_call")
            amount = 0
        elif cache_read is not None and cache_write is not None:
            # work_cost/pricing.rs rounds both cache charges and the total independently.
            # Neither part can exceed the total, but their sum can exceed it by one micro.
            if max(cache_read, cache_write) > amount or cache_read + cache_write > amount + 1:
                reasons.add("work_cost_mismatch")

        groups, key = (steps, index) if owner == session else (children, owner)
        subtotal, missing = groups.get(key, (0, 0))
        groups[key] = (subtotal + amount, missing + int(unknown))

    root = sum(money for money, _ in steps.values())
    family = root + sum(money for money, _ in children.values())
    cache = report.get("cacheSplit")
    if (
        not _matches(report.get("steps"), "stepIndex", steps)
        or not _matches(report.get("children"), "sessionId", children)
        or _micros(report.get("sessionTotalUsd")) != root
        or _micros(report.get("familyTotalUsd")) != family
        or not isinstance(cache, dict) or cache.keys() != {"readUsd", "writeUsd"}
        or _micros(cache["readUsd"]) != read or _micros(cache["writeUsd"]) != write
    ):
        reasons.add("work_cost_mismatch")
    return family


def assess_cost(cost: dict | None, session_id: str) -> dict:
    """Return a diagnostic subtotal and a nullable total eligible for decisions."""
    reasons: set[str] = set()
    call_ids: set[str] = set()
    if not isinstance(cost, dict):
        cost = {}
    if cost.keys() != {*_DIRECT, "human_minutes", "micros_per_minute", "work_cost"}:
        reasons.add("invalid_cost_fields")

    known = 0
    for field in _DIRECT:
        if _natural(cost.get(field)):
            known += cost[field]
        else:
            reasons.add("invalid_" + field)

    minutes, rate = cost.get("human_minutes"), cost.get("micros_per_minute")
    if _natural(minutes) and _natural(rate) and minutes * rate <= _MAX:
        known += minutes * rate
    else:
        reasons.add("invalid_human_cost")

    if session_id == "model-free":
        if cost.get("work_cost") is not None:
            reasons.add("unexpected_work_cost")
    else:
        known += _model_cost(cost.get("work_cost"), session_id, reasons, call_ids)
    if known > _MAX:
        # Keep a representable lower bound, never convert overflow into zero cost.
        reasons.add("cost_overflow")
        known = _MAX
    return {
        "complete": not reasons,
        "known_micros": known,
        "total_micros": None if reasons else known,
        "reasons": sorted(reasons),
        "call_ids": sorted(call_ids),
    }
