"""Single-tenant outcome ledger for the trusted release controller."""

from contextlib import contextmanager
import hashlib
import json
from pathlib import Path
import sqlite3
import time
import uuid

from .qa_cost import assess_cost

# 100 probes of 10 seconds each and the 300 second frontend verifier.
LEASE_SECONDS = 1800


def encoded(data) -> str:
    return json.dumps(data, sort_keys=True, allow_nan=False, separators=(",", ":"))


def fingerprint(data) -> str:
    return hashlib.sha256(encoded(data).encode()).hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


class Ledger:
    """One controller-owned directory per tenant. Serialize admission, never network I/O."""

    def __init__(self, path: Path, policy: dict, *, initialize=False, readonly=False):
        self.policy = policy
        mode = "ro" if readonly else "rw"
        self.db = sqlite3.connect(f"{path.as_uri()}?mode={mode}", uri=True, timeout=10)
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA foreign_keys=ON")
        try:
            if initialize:
                self._create()
            tables = {row[0] for row in self.db.execute("SELECT name FROM sqlite_schema WHERE type='table'")}
            require({"identity", "attempts", "usage", "incidents", "events"} <= tables, "Incomplete ledger")
            require(any(index["name"] == "billed_session" and index["unique"] and index["partial"]
                        for index in self.db.execute("PRAGMA index_list(attempts)")), "Missing session constraint")
            row = self.db.execute("SELECT tenant,evaluator_uid,worker_uid FROM identity WHERE singleton=1").fetchone()
            require(row and dict(row) == {k: policy[k] for k in row.keys()}, "Ledger identity mismatch")
        except (sqlite3.Error, ValueError):
            self.db.close()
            raise

    def _create(self):
        self.db.executescript("""
            BEGIN IMMEDIATE;
            CREATE TABLE identity(
                singleton INTEGER PRIMARY KEY CHECK(singleton=1), tenant TEXT NOT NULL,
                evaluator_uid INTEGER NOT NULL, worker_uid INTEGER NOT NULL
            );
            CREATE TABLE attempts(
                id TEXT PRIMARY KEY, order_id TEXT NOT NULL, revision INTEGER NOT NULL,
                release_id TEXT NOT NULL, sha TEXT NOT NULL, suite TEXT NOT NULL,
                owner TEXT NOT NULL, session TEXT NOT NULL, request TEXT NOT NULL,
                trace TEXT UNIQUE NOT NULL, created INTEGER NOT NULL, started INTEGER, deadline INTEGER NOT NULL,
                status TEXT NOT NULL CHECK(status IN ('deferred','running','done')),
                receipt TEXT, proof TEXT, price_hash TEXT, price TEXT, UNIQUE(order_id,revision)
            );
            CREATE INDEX active ON attempts(status,started);
            CREATE INDEX waiting ON attempts(status,deadline);
            CREATE UNIQUE INDEX billed_session ON attempts(session)
                WHERE session <> 'model-free';
            CREATE TABLE usage(
                call_hash TEXT PRIMARY KEY, attempt TEXT NOT NULL REFERENCES attempts(id)
            );
            CREATE INDEX usage_owner ON usage(attempt);
            CREATE TABLE incidents(
                key TEXT PRIMARY KEY, reason TEXT NOT NULL, first_seen INTEGER NOT NULL,
                last_seen INTEGER NOT NULL, occurrences INTEGER NOT NULL,
                latest TEXT NOT NULL REFERENCES attempts(id), closed INTEGER
            );
            CREATE INDEX open_incidents ON incidents(closed,first_seen);
            CREATE TABLE events(
                sequence INTEGER PRIMARY KEY, at INTEGER NOT NULL,
                attempt TEXT NOT NULL REFERENCES attempts(id), kind TEXT NOT NULL, details TEXT NOT NULL
            );
            CREATE INDEX history ON events(attempt,sequence);
        """)
        with self.db:
            self.db.execute("INSERT INTO identity VALUES(1,:tenant,:evaluator_uid,:worker_uid)", self.policy)

    def close(self):
        self.db.close()

    def _event(self, attempt, kind, details):
        self.db.execute("INSERT INTO events(at,attempt,kind,details) VALUES(?,?,?,?)",
                        (int(time.time()), attempt, kind, encoded(details)))

    @contextmanager
    def _write(self):
        with self.db:
            self.db.execute("BEGIN IMMEDIATE")
            now = int(time.time())
            expired = self.db.execute(
                "SELECT * FROM attempts WHERE (status='running' AND started<=?) "
                "OR (status IN ('running','deferred') AND deadline<=?)",
                (now - LEASE_SECONDS, now),
            ).fetchall()
            for row in expired:
                reason = "deadline" if row["deadline"] <= now else "lease_expired"
                self._finish(row, {"release": "BLOCKED", "checks": [], "verification": None},
                             [("controller", reason)], now)
            yield now

    def _attempt(self, key):
        row = self.db.execute("SELECT * FROM attempts WHERE id=?", (key,)).fetchone()
        require(row is not None, "Unknown attempt")
        return row

    def trace(self, key):
        return self._attempt(key)["trace"]

    def claim(self, job: dict, suite: str) -> bool:
        """Never grant a second worker the same attempt."""
        key = job["attempt"]
        digest = fingerprint(job)
        with self._write() as now:
            row = self.db.execute("SELECT * FROM attempts WHERE id=?", (key,)).fetchone()
            if row:
                require(row["request"] == digest and row["suite"] == suite, "Attempt conflict")
                self.evidence(row)
                if row["status"] != "deferred":
                    return False
            else:
                previous = self.db.execute(
                    "SELECT * FROM attempts WHERE order_id=? ORDER BY revision DESC LIMIT 1",
                    (job["order"],),
                ).fetchone()
                if previous:
                    require(previous["revision"] == 1 and job["revision"] == 2
                            and previous["status"] == "done" and previous["suite"] == suite
                            and previous["owner"] == job["owner"], "Invalid retest")
                else:
                    require(job["revision"] == 1, "Missing initial attempt")
                self.db.execute("""
                    INSERT INTO attempts(id,order_id,revision,release_id,sha,suite,owner,session,
                                         request,trace,created,deadline,status)
                    VALUES(?,?,?,?,?,?,?,?,?,?,?,?,'deferred')
                """, (key, job["order"], job["revision"], job["release_id"], job["sha"], suite,
                      job["owner"], job["session_id"], digest, uuid.uuid4().hex, now, job["deadline"]))
                self._event(key, "queued", {"request": digest})
            open_count = self.db.execute("SELECT count(*) FROM incidents WHERE closed IS NULL").fetchone()[0]
            active = self.db.execute("SELECT count(*) FROM attempts WHERE status='running'").fetchone()[0]
            # Retests can repair the issue holding the queue. They still need a worker slot.
            intake_closed = job["revision"] == 1 and open_count >= self.policy["max_open"]
            if job["deadline"] <= now:
                self._finish(self._attempt(key), {"release": "BLOCKED", "checks": [], "verification": None},
                             [("controller", "deadline")], now)
                return False
            if active >= self.policy["max_running"] or intake_closed:
                return False
            self.db.execute("UPDATE attempts SET status='running', started=? WHERE id=?", (now, key))
            self._event(key, "started", {"suite": suite})
            return True

    def finish(self, attempt, result, incidents, *, proof=None):
        with self._write() as now:
            row = self._attempt(attempt)
            if row["status"] != "running":
                return False
            self._finish(row, result, incidents, now, proof)
            return True

    def _finish(self, row, result, incidents, now, proof=None):
        key = row["id"]
        links = []
        for scope, reason in sorted(set(incidents)):
            issue = fingerprint([scope, reason])
            self.db.execute("""
                INSERT INTO incidents VALUES(?,?,?,?,1,?,NULL)
                ON CONFLICT(key) DO UPDATE SET
                    first_seen=CASE WHEN closed IS NULL THEN first_seen ELSE excluded.first_seen END,
                    last_seen=excluded.last_seen, occurrences=occurrences+1,
                    latest=excluded.latest, closed=NULL
            """, (issue, reason, now, now, key))
            links.append(issue)
        receipt = {
            **result, "tenant": self.policy["tenant"], "order": row["order_id"],
            "attempt": key, "revision": row["revision"], "owner": row["owner"],
            "sha": row["sha"], "release_id": row["release_id"], "suite": row["suite"],
            "trace": row["trace"], "request": row["request"], "started": row["started"],
            "deadline": row["deadline"], "finished": now, "incidents": links, "evaluator_uid": self.policy["evaluator_uid"],
            "worker_uid": self.policy["worker_uid"],
            "accepted": result["release"] in ("PASS", "FAIL"),
        }
        self._validate_proof(receipt, proof)
        self.db.execute("UPDATE attempts SET status='done',receipt=?,proof=? WHERE id=?",
                        (encoded(receipt), encoded(proof) if proof else None, key))
        self._event(key, "evaluated", {"digest": fingerprint(receipt), "incidents": links})

    @staticmethod
    def _validate_proof(receipt, proof):
        verification = receipt.get("verification")
        if verification is None:
            require(proof is None and receipt["release"] == "BLOCKED", "Missing verification")
            return
        require(isinstance(proof, dict) and isinstance(verification, dict)
                and verification.get("digest") == fingerprint(proof)
                and proof.get("traceId") == receipt["trace"], "Invalid verification")

    def evidence(self, row):
        if row["status"] != "done":
            history = [event[0] for event in self.db.execute(
                "SELECT kind FROM events WHERE attempt=? ORDER BY sequence", (row["id"],))]
            started = row["status"] == "running"
            require((row["started"] is not None) == started
                    and history == (["queued", "started"] if started else ["queued"])
                    and row["receipt"] is None and row["proof"] is None, "Inconsistent reservation")
            return None, None
        receipt = json.loads(row["receipt"] or "null")
        proof = json.loads(row["proof"] or "null")
        event = self.db.execute("SELECT details FROM events WHERE attempt=? AND kind='evaluated'",
                                (row["id"],)).fetchone()
        fields = ("revision", "owner", "sha", "release_id", "suite", "trace", "request", "started", "deadline")
        require(isinstance(receipt, dict) and event and receipt.get("attempt") == row["id"]
                and receipt.get("order") == row["order_id"] and receipt.get("tenant") == self.policy["tenant"]
                and all(receipt.get(k) == row[k] for k in fields)
                and json.loads(event["details"])["digest"] == fingerprint(receipt), "Invalid receipt")
        self._validate_proof(receipt, proof)
        return receipt, proof

    def proof(self, attempt):
        _, proof = self.evidence(self._attempt(attempt))
        require(proof is not None, "No static verification for this attempt")
        return proof

    def recorded_price(self, row):
        event = self.db.execute(
            "SELECT details FROM events WHERE attempt=? AND kind='priced' ORDER BY sequence DESC LIMIT 1",
            (row["id"],)).fetchone()
        if not event:
            require(row["price"] is None and row["price_hash"] is None, "Missing pricing event")
            return None
        details = json.loads(event["details"])
        require(row["status"] == "done" and details["digest"] == row["price_hash"]
                and encoded(details["assessment"]) == row["price"], "Inconsistent pricing event")
        return details["assessment"]

    def check_price(self, row, cost):
        assessment = assess_cost(cost, row["session"])
        calls = {fingerprint(cid) for cid in assessment.pop("call_ids")}
        recorded = {r[0] for r in self.db.execute("SELECT call_hash FROM usage WHERE attempt=?", (row["id"],))}
        require(assessment == self.recorded_price(row) and calls == recorded, "Invalid price")

    def price(self, attempt, receipt_digest, cost):
        """A separately metered export is sealed against this exact assessment."""
        with self._write():
            row = self._attempt(attempt)
            receipt, _ = self.evidence(row)
            require(receipt is not None and fingerprint(receipt) == receipt_digest,
                    "Cost does not match receipt")
            digest = fingerprint(cost)
            current = self.recorded_price(row)
            if row["price_hash"] == digest:
                self.check_price(row, cost)
                return
            require(not current or not current["complete"], "Final cost already recorded")
            assessment = assess_cost(cost, row["session"])
            calls = {fingerprint(cid) for cid in assessment.pop("call_ids")}
            prior = {item[0] for item in self.db.execute("SELECT call_hash FROM usage WHERE attempt=?", (attempt,))}
            require(prior <= calls, "Previously metered usage missing")
            if current:
                require(int(assessment["known_micros"]) >= int(current["known_micros"]), "Known costs would decrease")
            for call in calls - prior:
                self.db.execute("INSERT INTO usage VALUES(?,?)", (call, attempt))
            self.db.execute("UPDATE attempts SET price_hash=?,price=? WHERE id=?",
                            (digest, encoded(assessment), attempt))
            self._event(attempt, "priced", {"digest": digest, "assessment": assessment})

    def resolve(self, issue, version):
        with self._write() as now:
            row = self.db.execute("SELECT * FROM incidents WHERE key=?", (issue,)).fetchone()
            require(row and row["occurrences"] == version, "Unknown incident or stale version")
            if row["closed"] is None:
                self.db.execute("UPDATE incidents SET closed=? WHERE key=?", (now, issue))
                self._event(row["latest"], "resolved", {"incident": issue, "version": version})

    def status(self):
        with self._write() as now:
            issues = [dict(r) for r in self.db.execute(
                "SELECT * FROM incidents WHERE closed IS NULL ORDER BY first_seen,key")]
            queue = [dict(r) for r in self.db.execute("""
                SELECT id,order_id,status,? - created AS age_seconds FROM attempts
                WHERE status!='done' ORDER BY created,id
            """, (now,))]
            running = sum(item["status"] == "running" for item in queue)
            return {"tenant": self.policy["tenant"], "open": issues, "queue": queue,
                    "admitting": len(issues) < self.policy["max_open"] and running < self.policy["max_running"]}

    def report(self, attempt):
        with self._write():
            order = self._attempt(attempt)["order_id"]
            rows = self.db.execute("SELECT * FROM attempts WHERE order_id=? ORDER BY revision", (order,)).fetchall()
            attempts = []
            known = 0
            complete = True
            for row in rows:
                price = self.recorded_price(row)
                receipt, _ = self.evidence(row)
                known += int(price["known_micros"]) if price else 0
                complete = complete and bool(price and price["complete"])
                attempts.append({"id": row["id"], "status": row["status"], "receipt": receipt,
                                 "digest": fingerprint(receipt) if receipt else None, "cost": price})
            events = [dict(item) for item in self.db.execute("""
                SELECT sequence,at,attempt,kind,details FROM events JOIN attempts ON attempts.id=events.attempt
                WHERE order_id=? ORDER BY sequence
            """, (order,))]
            for item in events:
                item["details"] = json.loads(item["details"])
            latest = attempts[-1]["receipt"]
            overflow = known > 2**53 - 1
            complete = complete and not overflow
            return {"tenant": self.policy["tenant"], "order": order, "attempts": attempts, "events": events,
                    "known_micros": str(known) if overflow else known,
                    "reasons": ["cost_overflow"] if overflow else [],
                    "total_micros": known if complete else None,
                    "economics_ready": bool(complete and latest and latest["accepted"])}
