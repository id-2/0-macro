"""Emit a local workload or exercise the whole operator workflow."""

from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from dashboard import summary
from factory import read_events, transact
from ledger import require


def scenario(size):
    require(4 <= size <= 1000, "expected 4 to 1000 agents")
    roster = []
    for number in range(size):
        accepted = [69, 92, 97, 90][number] if number < 4 else 80
        roster.append({
            "id": f"agent-{number}", "role": "qa" if number == 3 else "builder",
            "scopes": ["sample"] if number < 4 else ["other"],
            "accepted": accepted, "attempts": 98,
        })

    batch = []

    def emit(actor, action, **data):
        batch.append({"actor": actor, "action": action, "id": f"event-{len(batch)}", "data": data})

    emit("owner", "open", agents=roster, budget=4200, minutes=45, review_minutes=1,
         minimum=2, caps={"explore": 150, "pilot": 200, "scale": 300})
    offers = [{"agent": a["id"], "seconds": 30, "quote": [35, 70, 110][i] if i < 3 else 1}
              for i, a in enumerate(roster)]
    for index in range(30):
        study = f"idea-{index}"
        for stage in ["explore", "pilot", "scale"]:
            key = f"{study}-{stage}"
            emit("owner", "award", task=key, parent=None, study=study, role="builder",
                 scope="sample", limit=150, deadline_seconds=45, failure_cost=400,
                 offers=offers if index == 0 and stage == "explore" else offers[:3])
            if index == 0 and stage == "explore":
                emit("agent-1", "award", task="verify", parent=key, study=study, role="qa",
                     scope="sample", limit=60, deadline_seconds=15, failure_cost=100,
                     offers=[{"agent": "agent-3", "quote": 50, "seconds": 10}])
                emit("agent-3", "submit", task="verify", artifact="check")
                emit("reviewer", "settle", task="verify", artifact="check",
                     proof="inspection", accepted=True, cost=40)
            emit("agent-1", "submit", task=key, artifact=key)
            emit("reviewer", "settle", task=key, artifact=key, proof=f"proof-{key}",
                 cost=60, accepted=index != 29)
            if stage == "scale" or index >= 6 or (stage == "pilot" and index >= 2):
                break
            for group in ("group-one", "group-two"):
                if stage == "explore":
                    emit("meter", "measure", kind="used", study=study, group=group, amount=0)
                    emit("meter", "measure", kind="repeated", study=study, group=group, amount=0)
                else:
                    emit("meter", "measure", kind="paid", study=study, group=group, amount=400)
    return batch


def verify():
    batch = scenario(1000)
    with TemporaryDirectory() as root:
        period = Path(root) / "daily"
        forecast = transact(period, batch)
        assert not period.exists()
        assert forecast["agents"] == 1000 and forecast["events"] == len(batch)
        assert forecast["remaining_minutes"] == 6
        assert forecast["spent"] == 2320 and forecast["reserved"] == 0
        assert forecast["available"] == 1880
        assert len(forecast["studies"]) == 30
        assert forecast["studies"]["idea-0"]["net"] == 580
        assert forecast["tasks"]["idea-29-explore"]["state"] == "rejected"
        assert transact(period, batch, commit=True) == forecast
        assert transact(period, batch, commit=True) == forecast
        view = summary(forecast, batch[0]["data"])
        assert view["accepted"] == 38 and view["rejected"] == 1 and view["slots"] == 6
        assert view["passed"] == {"explore": 29, "pilot": 6, "scale": 2}
        assert view["ready"] == {"explore": 1} and view["waiting"] == 27
        assert view["net"] == -720 and view["paid"] == 4 and view["repeat"] == 12
        assert summary(transact(period, [], at=4), batch[0]["data"])["review"] == 1
        assert summary(transact(period, [], at=1), batch[0]["data"])["waiting"] == 0
        raw = (period / "factory-v1.json").read_bytes()
        html = transact(period, [], html=True)
        assert html.startswith("<!doctype html>") and "<script" not in html
        assert all(name not in html for name in ("idea-0", "agent-1", "group-one", "proof-"))
        assert transact(period, [], html=True, at=4) != html
        assert (period / "factory-v1.json").read_bytes() == raw
        replay = transact(period, [], at=5)
        assert replay["spent"] == 40 and replay["reserved"] == 110
        assert replay["tasks"]["idea-0-explore"]["available"] == 40
        assert transact(period, batch[5:], at=5) == forecast
        # One agent is available for either a new idea or the proven study.
        new_order = dict(batch[1], id="first", data=dict(batch[1]["data"],
                         study="new", task="new", offers=batch[1]["data"]["offers"][1:2]))
        blocked = dict(batch[1], id="blocked", data=dict(batch[1]["data"],
                       task="premature", limit=301))
        chosen, skipped = transact(period, [new_order, blocked, batch[16]], queue=True, at=16)
        assert chosen == [batch[16]] and len(skipped) == 2
        assert transact(period, []) == forecast

        def refused(events, expected):
            try:
                transact(Path(root) / "denied", events, commit=True)
            except ValueError as error:
                assert expected in str(error), error
                assert not (Path(root) / "denied/factory-v1.json").exists()
            else:
                raise AssertionError(expected)

        refused(batch[:3] + [batch[5]], "children still active")
        refused(batch[:4] + [dict(batch[4], actor="agent-3")], "reviewer required")
        refused(batch[:4] + [dict(batch[4], data=dict(batch[4]["data"], artifact="old"))],
                "stale artifact")
        refused(batch[:5] + [dict(batch[4], actor="owner")], "event ID reused")
        refused(batch[:2] + [dict(batch[2], data=dict(batch[2]["data"], limit=90))],
                "child exceeds parent")
        refused(batch[:6] + [dict(batch[6], data=dict(batch[6]["data"], proof="inspection"))],
                "proof already consumed")
        refused(batch[:7] + [batch[11]], "insufficient evidence")
        refused(batch[:8] + [dict(batch[7], id="again")], "duplicate or out-of-order")
        refund = dict(batch[15], id="refund", data=dict(batch[15]["data"], kind="refunded"))
        refused(batch[:16] + [refund, batch[16]], "insufficient evidence")
        short = deepcopy(batch[:3])
        short[0]["data"]["minutes"] = 1
        refused(short, "review time exhausted")
        paused = dict(id="stop", actor="owner", action="pause", data={"paused": True})
        refused(batch[:1] + [paused, batch[1]], "awards paused")
        assert transact(period, [paused, batch[6]], at=6)["paused"]
        try:
            read_events('[{"cost":1,"cost":2}]')
        except ValueError as error:
            assert "duplicate field" in str(error)
        else:
            raise AssertionError("duplicate fields accepted")

        # Two different assignments compete for the last available reserve.
        race = Path(root) / "race"
        opening = deepcopy(batch[0])
        opening["data"]["budget"] = 150
        transact(race, [opening], commit=True)
        first = batch[1]
        second = dict(first, id="next", data=dict(first["data"], task="other", study="other"))

        def attempt(event):
            try:
                transact(race, [event], commit=True)
                return True
            except ValueError as error:
                assert "period budget exhausted" in str(error)
                return False

        with ThreadPoolExecutor(max_workers=2) as pool:
            assert sum(pool.map(attempt, [first, second])) == 1
        assert transact(race, [])["reserved"] == 150
    print("Replay, evidence, concurrency and budget checks passed")


if __name__ == "__main__":
    if sys.argv[1:] == ["--verify"]:
        verify()
    else:
        print(json.dumps(scenario(int(sys.argv[1]))))
