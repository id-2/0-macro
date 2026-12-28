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

    def __init__(self, path: Path, policy: dict):
        self.policy = policy
        self.db = sqlite3.connect(path, timeout=10)
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA foreign_keys=ON")
        self.db.executescript("""
            CREATE TABLE IF NOT EXISTS identity(
                singleton INTEGER PRIMARY KEY CHECK(singleton=1), tenant TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS attempts(
                id TEXT PRIMARY KEY, order_id TEXT NOT NULL, revision INTEGER NOT NULL,
                release_id TEXT NOT NULL, sha TEXT NOT NULL, suite TEXT NOT NULL,
                owner TEXT NOT NULL, session TEXT NOT NULL, request TEXT NOT NULL,
                trace TEXT UNIQUE NOT NULL, created INTEGER NOT NULL, started INTEGER, deadline INTEGER NOT NULL,
                status TEXT NOT NULL CHECK(status IN ('deferred','running','done')),
                receipt TEXT, price_hash TEXT, price TEXT, UNIQUE(order_id,revision)
            );
            CREATE INDEX IF NOT EXISTS active ON attempts(status,started);
            CREATE INDEX IF NOT EXISTS waiting ON attempts(status,deadline);
            CREATE UNIQUE INDEX IF NOT EXISTS billed_session ON attempts(session)
                WHERE session <> 'model-free';
            CREATE TABLE IF NOT EXISTS usage(
                call_hash TEXT PRIMARY KEY, attempt TEXT NOT NULL REFERENCES attempts(id)
            );
            CREATE INDEX IF NOT EXISTS usage_owner ON usage(attempt);
            CREATE TABLE IF NOT EXISTS incidents(
                key TEXT PRIMARY KEY, reason TEXT NOT NULL, first_seen INTEGER NOT NULL,
                last_seen INTEGER NOT NULL, occurrences INTEGER NOT NULL,
                latest TEXT NOT NULL REFERENCES attempts(id), closed INTEGER
            );
            CREATE INDEX IF NOT EXISTS open_incidents ON incidents(closed,first_seen);
            CREATE TABLE IF NOT EXISTS events(
                sequence INTEGER PRIMARY KEY, at INTEGER NOT NULL,
                attempt TEXT NOT NULL REFERENCES attempts(id), kind TEXT NOT NULL, details TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS history ON events(attempt,sequence);
        """)
        with self.db:
            self.db.execute("INSERT OR IGNORE INTO identity VALUES(1,?)", (policy["tenant"],))
            tenant = self.db.execute("SELECT tenant FROM identity").fetchone()[0]
        if tenant != policy["tenant"]:
            self.db.close()
            raise ValueError("Tenant mismatch")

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

    def finish(self, attempt, result, incidents):
        with self._write() as now:
            row = self._attempt(attempt)
            if row["status"] != "running":
                return False
            self._finish(row, result, incidents, now)
            return True

    def _finish(self, row, result, incidents, now):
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
        self.db.execute("UPDATE attempts SET status='done',receipt=? WHERE id=?", (encoded(receipt), key))
        self._event(key, "evaluated", {"digest": fingerprint(receipt), "incidents": links})

    def price(self, attempt, receipt_digest, cost):
        """A separately metered export is sealed against this exact assessment."""
        with self._write():
            row = self._attempt(attempt)
            require(row["status"] == "done" and fingerprint(json.loads(row["receipt"])) == receipt_digest,
                    "Cost does not match receipt")
            digest = fingerprint(cost)
            if row["price_hash"] == digest:
                return
            current = json.loads(row["price"]) if row["price"] else None
            require(not current or not current["complete"], "Final cost already recorded")
            assessment = assess_cost(cost, row["session"])
            calls = {fingerprint(cid) for cid in assessment.pop("call_ids")}
            prior = {item[0] for item in self.db.execute("SELECT call_hash FROM usage WHERE attempt=?", (attempt,))}
            require(prior <= calls, "Previously metered usage missing")
            if current:
                require(assessment["known_micros"] >= current["known_micros"], "Known costs would decrease")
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
                price = json.loads(row["price"]) if row["price"] else None
                receipt = json.loads(row["receipt"]) if row["receipt"] else None
                known += price["known_micros"] if price else 0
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
            complete = complete and known <= 2**53 - 1
            return {"tenant": self.policy["tenant"], "order": order, "attempts": attempts, "events": events,
                    "known_micros": known, "total_micros": known if complete else None,
                    "economics_ready": bool(complete and latest and latest["accepted"])}
