"""Single-operator factory accounting. All money is integer cents."""

from collections import Counter
from fractions import Fraction
import json
from pathlib import Path
import re


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def positive(value, minimum=1):
    require(type(value) is int and minimum <= value <= 10**12, "integer out of range")
    return value


def tag(value):
    require(isinstance(value, str) and re.fullmatch(r"[a-zA-Z0-9_-]{1,96}", value),
            "expected opaque ID")
    return value


def fields(record, names):
    require(isinstance(record, dict) and set(record) == set(names.split()),
            f"expected fields: {names}")


def factory_roles():
    path = Path(__file__).resolve().parents[2] / "extensions/rox.factory/rox-extension.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    for tool in manifest["contributions"]:
        if tool["kind"] == "agentTool" and tool["id"] == "assign":
            return tool["inputSchema"]["properties"]["role"]["enum"]
    raise ValueError("missing factory assignment contract")


class Ledger:
    """Fold a trusted stream in order. Discard the entire instance on error."""

    def __init__(self):
        self.policy = None
        self.roster = {}
        self.tasks = {}
        self.studies = {}
        self.events = {}
        self.proofs = set()
        self.paused = False
        self.minutes = self.spent = self.reserved = 0

    def apply(self, event):
        fields(event, "id actor action data")
        key = tag(event["id"])
        actor = tag(event["actor"])
        action = tag(event["action"])
        data = event["data"]
        # Canonical JSON keeps booleans distinct from numbers on redelivery.
        encoded = json.dumps(event, sort_keys=True, allow_nan=False, separators=(",", ":"))
        if key in self.events:
            require(self.events[key] == encoded, "event ID reused with a different payload")
            return

        if action == "open":
            require(actor == "owner" and self.policy is None, "period already open or wrong actor")
            self.open_period(data)
        else:
            require(self.policy is not None, "open a period first")
            if action == "pause":
                fields(data, "paused")
                require(actor == "owner" and type(data["paused"]) is bool, "owner required")
                self.paused = data["paused"]
            elif action == "award":
                self.award(actor, data)
            elif action == "submit":
                fields(data, "task artifact")
                task = self.active(data["task"])
                require(actor == task["agent"] and not task["artifact"], "wrong or stale assignment")
                require(not task["open_children"], "children still active")
                task["artifact"] = tag(data["artifact"])
            elif action == "settle":
                self.settle(actor, data)
            elif action == "measure":
                self.measure(actor, data)
            else:
                raise ValueError("unknown action")
        self.events[key] = encoded

    def open_period(self, data):
        fields(data, "budget minutes review_minutes minimum caps agents")
        fields(data["caps"], "explore pilot scale")
        for name in ("budget", "minutes", "review_minutes", "minimum"):
            positive(data[name])
        for amount in data["caps"].values():
            positive(amount)
        require(isinstance(data["agents"], list) and data["agents"], "empty roster")
        roles = factory_roles()
        for profile in data["agents"]:
            fields(profile, "id role scopes accepted attempts")
            agent = tag(profile["id"])
            require(agent not in self.roster and agent not in ("owner", "reviewer", "meter"),
                    "duplicate or reserved identity")
            require(profile["role"] in roles, "unknown role")
            require(isinstance(profile["scopes"], list), "expected scope list")
            for scope in profile["scopes"]:
                tag(scope)
            require(positive(profile["accepted"], 0) <= positive(profile["attempts"], 0),
                    "acceptance count exceeds attempts")
            self.roster[agent] = dict(profile, busy=False)
        self.policy = data

    def active(self, key):
        task = self.tasks.get(tag(key))
        require(task and task["state"] == "assigned", "unknown or closed task")
        return task

    def select(self, data):
        role = tag(data["role"])
        scope = tag(data["scope"])
        deadline = positive(data["deadline_seconds"])
        penalty = positive(data["failure_cost"], 0)
        offers = data["offers"]
        require(isinstance(offers, list), "expected offers")
        seen = set()
        ranked = []
        for offer in offers:
            fields(offer, "agent quote seconds")
            agent = tag(offer["agent"])
            require(agent not in seen, "duplicate offer")
            seen.add(agent)
            profile = self.roster.get(agent)
            quote = positive(offer["quote"])
            seconds = positive(offer["seconds"])
            if not profile or profile["busy"] or profile["role"] != role:
                continue
            if scope not in profile["scopes"] or seconds > deadline or quote > data["limit"]:
                continue

            # Add one prior success and one prior failure. A new agent cannot
            # win simply by claiming a perfect acceptance history.
            success = Fraction(profile["accepted"] + 1, profile["attempts"] + 2)
            expected = quote + penalty * (1 - success)
            ranked.append((expected, seconds, agent, quote))

        require(ranked, "no eligible bid")
        expected, _, agent, quote = min(ranked)
        return agent, quote, round(expected)

    def award(self, actor, data):
        fields(data, "task parent study role scope limit deadline_seconds failure_cost offers")
        require(not self.paused, "awards paused")
        key = tag(data["task"])
        require(key not in self.tasks, "task ID already assigned")
        limit = positive(data["limit"])
        study_id = tag(data["study"])
        minutes = self.minutes + self.policy["review_minutes"]
        require(minutes <= self.policy["minutes"], "review time exhausted")
        agent, quote, expected = self.select(data)
        parent_id = data["parent"]

        if parent_id is not None:
            parent = self.active(parent_id)
            require(actor == parent["agent"] and not parent["artifact"], "delegation denied")
            require(study_id == parent["study"] and data["scope"] == parent["scope"],
                    "delegation outside study or scope")
            require(limit <= parent["available"], "child exceeds parent reserve")
            stage = parent["stage"]
            parent["available"] -= limit
            parent["open_children"] += 1
        else:
            require(actor == "owner", "owner required")
            study = self.studies.get(study_id, {
                "active": None, "passed": [], "costs": Counter(), "groups": {},
            })
            require(not study["active"], "study has an active assignment")
            stage = self.funnel(study)["eligible"]
            require(stage, "insufficient evidence or study complete")
            remaining = self.policy["caps"][stage] - study["costs"][stage]
            require(limit <= remaining, "stage budget exhausted")
            if stage == "scale":
                require(limit <= self.funnel(study)["net"], "uncovered expansion")
            require(self.spent + self.reserved + limit <= self.policy["budget"],
                    "period budget exhausted")
            self.reserved += limit
            study["active"] = key
            self.studies[study_id] = study

        self.minutes = minutes
        self.roster[agent]["busy"] = True
        self.tasks[key] = {
            "state": "assigned", "parent": parent_id, "agent": agent, "study": study_id,
            "scope": data["scope"], "stage": stage, "quote": quote, "expected": expected,
            "available": limit - quote, "open_children": 0, "artifact": None,
            "assign": {"taskId": key, "role": data["role"]},
        }

    def settle(self, actor, data):
        fields(data, "task artifact proof accepted cost")
        require(actor == "reviewer", "reviewer required")
        task = self.active(data["task"])
        require(not task["open_children"], "children still active")
        proof = tag(data["proof"])
        require(proof not in self.proofs, "proof already consumed")
        require(type(data["accepted"]) is bool, "expected boolean verdict")
        require(data["artifact"] == task["artifact"], "stale artifact")
        require(task["artifact"] or not data["accepted"], "missing artifact")
        cost = positive(data["cost"], 0)
        require(cost <= task["quote"], "cost exceeds awarded quote")

        self.proofs.add(proof)
        task.update(cost=cost, proof=proof, state="accepted" if data["accepted"] else "rejected")
        profile = self.roster[task["agent"]]
        profile["busy"] = False
        profile["attempts"] += 1
        if data["accepted"]:
            profile["accepted"] += 1

        # Child spending moves from reserved to spent immediately. Only
        # unused room moves back up. A parent cost always excludes children.
        self.spent += cost
        self.reserved -= cost
        study = self.studies[task["study"]]
        study["costs"][task["stage"]] += cost
        unused = task["available"] + task["quote"] - cost
        task["available"] = 0
        if task["parent"] is not None:
            parent = self.active(task["parent"])
            parent["open_children"] -= 1
            parent["available"] += unused
        else:
            self.reserved -= unused
            study["active"] = None
            if data["accepted"]:
                study["passed"].append(task["stage"])

    def measure(self, actor, data):
        fields(data, "study group kind amount")
        require(actor == "meter", "meter required")
        study = self.studies.get(tag(data["study"]))
        require(study and "explore" in study["passed"], "no accepted prototype")
        group = tag(data["group"])
        kind = tag(data["kind"])
        amount = positive(data["amount"], 0)
        groups = study["groups"]
        previous = groups.get(group, {}).get("kind")
        sequence = {"used": None, "repeated": "used", "paid": "repeated", "refunded": "paid"}
        require(kind in sequence and previous == sequence[kind], "duplicate or out-of-order signal")
        if kind == "paid":
            require("pilot" in study["passed"] and amount > 0, "payment before accepted pilot")
        elif kind == "refunded":
            require(amount == groups[group]["amount"], "refund must match payment")
        else:
            require(amount == 0, "unexpected amount")
        groups[group] = {"kind": kind, "amount": amount}

    def funnel(self, study):
        counts = Counter(x["kind"] for x in study["groups"].values())
        paid = counts["paid"]
        repeat = len(study["groups"]) - counts["used"]
        receipts = sum(x["amount"] for x in study["groups"].values() if x["kind"] == "paid")
        net = receipts - sum(study["costs"].values())
        minimum = self.policy["minimum"]
        eligible = None
        if not study["active"]:
            if "explore" not in study["passed"]:
                eligible = "explore"
            elif "pilot" not in study["passed"]:
                if repeat >= minimum:
                    eligible = "pilot"
            elif "scale" not in study["passed"] and paid >= minimum and net > 0:
                eligible = "scale"
        return {"used": len(study["groups"]), "repeat": repeat, "paid": paid,
                "refunds": counts["refunded"], "net": net, "eligible": eligible,
                "active": study["active"], "passed": study["passed"], "spent": dict(study["costs"])}

    def queue(self, events):
        """Choose root awards greedily on this disposable ledger copy."""
        orders = []
        rank = {"scale": 0, "pilot": 1, "explore": 2, None: 3}
        for event in events:
            fields(event, "id actor action data")
            order = event["data"]
            require(event["actor"] == "owner" and event["action"] == "award",
                    "queue accepts only owner awards")
            require(isinstance(order, dict) and order.get("parent") is None,
                    "queue accepts only root tasks")
            study = self.studies.get(tag(order.get("study")))
            stats = self.funnel(study) if study else {"eligible": "explore", "net": 0, "repeat": 0}
            priority = (rank[stats["eligible"]], -stats["net"], -stats["repeat"], tag(event["id"]))
            orders.append((priority, event))

        selected = []
        skipped = []
        for _, event in sorted(orders, key=lambda pair: pair[0]):
            key = event["id"]
            if key in self.events:
                self.apply(event)
                continue
            try:
                self.apply(event)
            except ValueError as error:
                skipped.append((key, str(error)))
            else:
                selected.append(event)
        return selected, skipped

    def report(self):
        require(self.policy, "no open period")
        return {
            "agents": len(self.roster), "events": len(self.events), "paused": self.paused,
            "spent": self.spent, "reserved": self.reserved,
            "available": self.policy["budget"] - self.spent - self.reserved,
            "remaining_minutes": self.policy["minutes"] - self.minutes,
            "tasks": self.tasks,
            "studies": {key: self.funnel(study) for key, study in self.studies.items()},
        }
