"""Durable SQLite (WAL) store for webhook idempotency, Slack<->Linear<->GitHub correlation, and single-worker leases."""

from __future__ import annotations

import os
import sqlite3
import threading
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Literal, Optional


PUBLICATION_STEP_SECONDS = 300
PublicationStatus = Literal["in_review", "linear_sync_required", "publication_uncertain"]


@dataclass(frozen=True)
class TaskRecord:
    canonical_key: str
    source: str
    slack_channel: Optional[str]
    slack_ts: Optional[str]
    linear_issue_id: Optional[str]
    linear_identifier: Optional[str]
    github_issue_number: Optional[int]
    pr_number: Optional[int]
    branch_name: Optional[str]
    status: str
    worker_id: Optional[str]
    created_at: float
    updated_at: float


@dataclass(frozen=True)
class ReviewStep:
    canonical_key: str
    state: str
    reason: Optional[str]
    pr_number: Optional[int]
    branch_name: Optional[str]
    head_sha: Optional[str]
    merge_sha: Optional[str]


# A step in any other state holds the next task.
CLOSED_REVIEW_STATES = "('released', 'dismissed')"


class AutomationStore:
    """Thread-safe SQLite store guaranteeing idempotent event ingestion and single-worker locks."""

    def __init__(self, db_path: str, *, review_sequence: bool = False) -> None:
        self.db_path = db_path
        self.review_sequence = review_sequence
        if db_path != ":memory:":
            db = Path(db_path)
            db.parent.mkdir(parents=True, exist_ok=True)
            db.touch(mode=0o600, exist_ok=True)
            os.chmod(db, 0o600)
        self._lock = threading.RLock()
        self._conn = sqlite3.connect(db_path, check_same_thread=False)
        self._conn.row_factory = sqlite3.Row
        with self._lock:
            self._conn.execute("PRAGMA journal_mode=WAL;")
            self._conn.execute("PRAGMA foreign_keys=ON;")
            self._conn.execute("PRAGMA busy_timeout=5000;")
            self._init_schema()

    def _init_schema(self) -> None:
        self._conn.executescript(
            """
            CREATE TABLE IF NOT EXISTS processed_events (
                event_key TEXT PRIMARY KEY,
                source TEXT NOT NULL,
                created_at REAL NOT NULL
            );

            CREATE TABLE IF NOT EXISTS canonical_tasks (
                canonical_key TEXT PRIMARY KEY,
                source TEXT NOT NULL,
                slack_channel TEXT,
                slack_ts TEXT,
                linear_issue_id TEXT,
                linear_identifier TEXT,
                github_issue_number INTEGER,
                pr_number INTEGER,
                branch_name TEXT,
                status TEXT NOT NULL DEFAULT 'queued',
                worker_id TEXT,
                lease_expires_at REAL,
                created_at REAL NOT NULL,
                updated_at REAL NOT NULL
            );

            CREATE UNIQUE INDEX IF NOT EXISTS idx_tasks_slack
                ON canonical_tasks(slack_channel, slack_ts)
                WHERE slack_channel IS NOT NULL AND slack_ts IS NOT NULL;

            CREATE UNIQUE INDEX IF NOT EXISTS idx_tasks_linear_id
                ON canonical_tasks(linear_issue_id)
                WHERE linear_issue_id IS NOT NULL;

            CREATE UNIQUE INDEX IF NOT EXISTS idx_tasks_github_issue
                ON canonical_tasks(github_issue_number)
                WHERE github_issue_number IS NOT NULL;

            CREATE TABLE IF NOT EXISTS github_mirror_attempts (
                canonical_key TEXT PRIMARY KEY REFERENCES canonical_tasks(canonical_key),
                token TEXT NOT NULL UNIQUE,
                candidate_number INTEGER
            );

            CREATE TABLE IF NOT EXISTS review_steps (
                canonical_key TEXT PRIMARY KEY REFERENCES canonical_tasks(canonical_key),
                state TEXT NOT NULL,
                reason TEXT,
                pr_number INTEGER,
                branch_name TEXT,
                head_sha TEXT,
                merge_sha TEXT UNIQUE,
                receipt TEXT,
                updated_at REAL NOT NULL
            );

            CREATE TABLE IF NOT EXISTS kv_state (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at REAL NOT NULL
            );
            """
        )
        self._conn.commit()

    def close(self) -> None:
        with self._lock:
            self._conn.close()

    def record_event_once(self, event_key: str, source: str) -> bool:
        """Insert event_key once. Returns True if new, False if duplicate."""
        with self._lock:
            cur = self._conn.execute(
                "INSERT OR IGNORE INTO processed_events(event_key, source, created_at) VALUES (?, ?, ?)",
                (event_key, source, time.time()),
            )
            self._conn.commit()
            return cur.rowcount == 1

    def delete_event(self, event_key: str) -> None:
        """Release a previously claimed event_key when transient intake fails before side effects."""
        with self._lock:
            self._conn.execute("DELETE FROM processed_events WHERE event_key = ?", (event_key,))
            self._conn.commit()

    def _row_to_task(self, row: sqlite3.Row | None) -> Optional[TaskRecord]:
        if row is None:
            return None
        return TaskRecord(
            canonical_key=row["canonical_key"],
            source=row["source"],
            slack_channel=row["slack_channel"],
            slack_ts=row["slack_ts"],
            linear_issue_id=row["linear_issue_id"],
            linear_identifier=row["linear_identifier"],
            github_issue_number=row["github_issue_number"],
            pr_number=row["pr_number"],
            branch_name=row["branch_name"],
            status=row["status"],
            worker_id=row["worker_id"],
            created_at=row["created_at"],
            updated_at=row["updated_at"],
        )

    def find_task(
        self,
        *,
        slack_channel: str | None = None,
        slack_ts: str | None = None,
        linear_issue_id: str | None = None,
        linear_identifier: str | None = None,
        github_issue_number: int | None = None,
    ) -> Optional[TaskRecord]:
        with self._lock:
            if linear_issue_id:
                row = self._conn.execute(
                    "SELECT * FROM canonical_tasks WHERE linear_issue_id = ?", (linear_issue_id,)
                ).fetchone()
                if row:
                    return self._row_to_task(row)
            if linear_identifier:
                row = self._conn.execute(
                    "SELECT * FROM canonical_tasks WHERE linear_identifier = ?", (linear_identifier,)
                ).fetchone()
                if row:
                    return self._row_to_task(row)
            if github_issue_number is not None:
                row = self._conn.execute(
                    "SELECT * FROM canonical_tasks WHERE github_issue_number = ?", (github_issue_number,)
                ).fetchone()
                if row:
                    return self._row_to_task(row)
            if slack_channel and slack_ts:
                row = self._conn.execute(
                    "SELECT * FROM canonical_tasks WHERE slack_channel = ? AND slack_ts = ?",
                    (slack_channel, slack_ts),
                ).fetchone()
                if row:
                    return self._row_to_task(row)
            return None

    def find_task_by_key(self, canonical_key: str) -> TaskRecord | None:
        with self._lock:
            row = self._conn.execute(
                "SELECT * FROM canonical_tasks WHERE canonical_key = ?", (canonical_key,),
            ).fetchone()
            return self._row_to_task(row)

    def try_claim_github_mirror(
        self,
        *,
        canonical_key: str,
        token: str,
        source: str,
        linear_issue_id: str,
        linear_identifier: str,
        branch_name: str,
        slack_channel: str | None = None,
        slack_ts: str | None = None,
    ) -> bool:
        """Commit ownership before POST. Unlike worker leases, a mirror claim never expires."""
        now = time.time()
        with self._lock, self._conn:
            cur = self._conn.execute(
                """
                INSERT INTO canonical_tasks(
                    canonical_key, source, linear_issue_id, linear_identifier, branch_name,
                    slack_channel, slack_ts, status, created_at, updated_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, 'creating', ?, ?)
                ON CONFLICT(linear_issue_id) WHERE linear_issue_id IS NOT NULL DO UPDATE SET
                    status = 'creating',
                    slack_channel = COALESCE(excluded.slack_channel, slack_channel),
                    slack_ts = COALESCE(excluded.slack_ts, slack_ts),
                    updated_at = excluded.updated_at
                WHERE status IN ('queued', 'quarantined') AND github_issue_number IS NULL
                RETURNING canonical_key
                """,
                (canonical_key, source, linear_issue_id, linear_identifier, branch_name,
                 slack_channel, slack_ts, now, now),
            )
            row = cur.fetchone()
            if row is None:
                return False
            self._conn.execute(
                "INSERT INTO github_mirror_attempts(canonical_key, token) VALUES (?, ?)",
                (row["canonical_key"], token),
            )
            return True

    def note_github_mirror_candidate(self, token: str, number: int) -> bool:
        with self._lock, self._conn:
            cur = self._conn.execute(
                """
                UPDATE github_mirror_attempts
                SET candidate_number = ?
                WHERE token = ? AND (candidate_number IS NULL OR candidate_number > ?)
                """,
                (number, token, number),
            )
            return cur.rowcount == 1

    def get_github_mirror_candidate(self, canonical_key: str) -> tuple[str, int] | None:
        with self._lock:
            row = self._conn.execute(
                "SELECT token, candidate_number FROM github_mirror_attempts WHERE canonical_key = ?",
                (canonical_key,),
            ).fetchone()
            return (row["token"], row["candidate_number"]) if row and row["candidate_number"] is not None else None

    def mark_github_mirror_uncertain(self, linear_issue_id: str) -> None:
        with self._lock, self._conn:
            self._conn.execute(
                "UPDATE canonical_tasks SET status = 'mirror_uncertain', updated_at = ? "
                "WHERE linear_issue_id = ? AND status = 'creating' AND github_issue_number IS NULL",
                (time.time(), linear_issue_id),
            )

    def finish_github_mirror(
        self, linear_issue_id: str, number: int, *, read_back: bool = False, held: bool = False,
    ) -> bool:
        with self._lock, self._conn:
            cur = self._conn.execute(
                """
                UPDATE canonical_tasks SET github_issue_number = ?, status = ?, updated_at = ?
                WHERE linear_issue_id = ? AND status = ? AND github_issue_number IS NULL
                  AND (? = 0 OR EXISTS (
                      SELECT 1 FROM github_mirror_attempts
                      WHERE github_mirror_attempts.canonical_key = canonical_tasks.canonical_key AND candidate_number = ?
                  ))
                """,
                (number, "needs_human" if held else "intake_linking", time.time(), linear_issue_id,
                 "mirror_uncertain" if read_back else "creating", read_back, number),
            )
            return cur.rowcount == 1

    def finish_intake_link(self, canonical_key: str, confirmed: bool) -> None:
        with self._lock, self._conn:
            self._conn.execute(
                "UPDATE canonical_tasks SET status = ?, updated_at = ? "
                "WHERE canonical_key = ? AND status = 'intake_linking'",
                ("queued" if confirmed else "intake_sync_uncertain", time.time(), canonical_key),
            )

    def upsert_task(
        self,
        *,
        canonical_key: str,
        source: str,
        slack_channel: str | None = None,
        slack_ts: str | None = None,
        linear_issue_id: str | None = None,
        linear_identifier: str | None = None,
        github_issue_number: int | None = None,
        pr_number: int | None = None,
        branch_name: str | None = None,
        status: str = "queued",
    ) -> TaskRecord:
        now = time.time()
        with self._lock, self._conn:
            self._conn.execute("BEGIN IMMEDIATE")
            existing = self.find_task(
                slack_channel=slack_channel,
                slack_ts=slack_ts,
                linear_issue_id=linear_issue_id,
                linear_identifier=None if linear_issue_id else linear_identifier,
                github_issue_number=github_issue_number,
            )
            if existing is None:
                row_by_key = self._conn.execute(
                    "SELECT * FROM canonical_tasks WHERE canonical_key = ?", (canonical_key,)
                ).fetchone()
                existing = self._row_to_task(row_by_key)

            if existing is not None:
                if linear_issue_id and existing.linear_issue_id not in (None, linear_issue_id):
                    raise ValueError("Cannot reassign a task to another Linear issue")
                if github_issue_number is not None and existing.github_issue_number not in (None, github_issue_number):
                    raise ValueError("Cannot reassign a task to another GitHub issue")
                # A stale reconciler or concurrent intake can add metadata, not release a claim.
                status = existing.status
                if status != "queued":
                    branch_name = None
                self._conn.execute(
                    """
                    UPDATE canonical_tasks SET
                        slack_channel = COALESCE(?, slack_channel),
                        slack_ts = COALESCE(?, slack_ts),
                        linear_issue_id = COALESCE(?, linear_issue_id),
                        linear_identifier = COALESCE(?, linear_identifier),
                        github_issue_number = COALESCE(?, github_issue_number),
                        pr_number = COALESCE(?, pr_number),
                        branch_name = COALESCE(?, branch_name),
                        status = ?,
                        updated_at = ?
                    WHERE canonical_key = ?
                    """,
                    (
                        slack_channel,
                        slack_ts,
                        linear_issue_id,
                        linear_identifier,
                        github_issue_number,
                        pr_number,
                        branch_name,
                        status,
                        now,
                        existing.canonical_key,
                    ),
                )
                row = self._conn.execute(
                    "SELECT * FROM canonical_tasks WHERE canonical_key = ?", (existing.canonical_key,)
                ).fetchone()
                return self._row_to_task(row)  # type: ignore[return-value]

            self._conn.execute(
                """
                INSERT INTO canonical_tasks(
                    canonical_key, source, slack_channel, slack_ts,
                    linear_issue_id, linear_identifier, github_issue_number,
                    pr_number, branch_name, status, created_at, updated_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    canonical_key,
                    source,
                    slack_channel,
                    slack_ts,
                    linear_issue_id,
                    linear_identifier,
                    github_issue_number,
                    pr_number,
                    branch_name,
                    status,
                    now,
                    now,
                ),
            )
            row = self._conn.execute(
                "SELECT * FROM canonical_tasks WHERE canonical_key = ?", (canonical_key,)
            ).fetchone()
            return self._row_to_task(row)  # type: ignore[return-value]

    def active_worker_count(self) -> int:
        now = time.time()
        with self._lock:
            row = self._conn.execute(
                "SELECT count(*) AS c FROM canonical_tasks WHERE status = 'running' AND (lease_expires_at IS NULL OR lease_expires_at > ?)",
                (now,),
            ).fetchone()
            return int(row["c"]) if row else 0

    def try_claim_execution(self, canonical_key: str, worker_id: str, max_concurrent: int, lease_seconds: int = 3600) -> bool:
        """Atomically claim a queued task or replace an expired execution, never a publication."""
        with self._lock, self._conn:
            self._conn.execute("BEGIN IMMEDIATE")
            now = time.time()
            # An abandoned publication frees capacity, never the affected card.
            self._conn.execute(
                """
                UPDATE canonical_tasks SET status = 'publication_uncertain', lease_expires_at = NULL, updated_at = ?
                WHERE status = 'publishing' AND COALESCE(lease_expires_at, updated_at + ?) <= ?
                """,
                (now, PUBLICATION_STEP_SECONDS, now),
            )
            active = self._conn.execute(
                "SELECT count(*) AS c FROM canonical_tasks "
                "WHERE status = 'publishing' OR (status = 'running' AND (lease_expires_at IS NULL OR lease_expires_at > ?))",
                (now,),
            ).fetchone()["c"]
            if self.review_sequence:
                # One task at a time, and only after the previous one was released.
                max_concurrent = 1
                if self._open_review_row() is not None:
                    return False
            if int(active) >= max_concurrent:
                return False

            cur = self._conn.execute(
                """
                UPDATE canonical_tasks
                SET status = 'running', worker_id = ?, lease_expires_at = ?, updated_at = ?
                WHERE canonical_key = ? AND (status = 'queued' OR (status = 'running' AND lease_expires_at <= ?))
                """,
                (worker_id, now + lease_seconds, now, canonical_key, now),
            )
            return cur.rowcount == 1

    def begin_publication(self, canonical_key: str, worker_id: str) -> bool:
        """Reserve the external steps before the first mutation; this phase cannot be re-leased."""
        with self._lock, self._conn:
            self._conn.execute("BEGIN IMMEDIATE")
            now = time.time()
            cur = self._conn.execute(
                """
                UPDATE canonical_tasks SET status = 'publishing', lease_expires_at = ?, updated_at = ?
                WHERE canonical_key = ? AND worker_id = ? AND status = 'running' AND lease_expires_at > ?
                """,
                (now + PUBLICATION_STEP_SECONDS, now, canonical_key, worker_id, now),
            )
            if cur.rowcount == 1 and self.review_sequence:
                # Hold the queue before the first remote write, so a crash cannot skip the review.
                self._conn.execute(
                    "INSERT INTO review_steps(canonical_key, state, updated_at) VALUES (?, 'publishing', ?)",
                    (canonical_key, now),
                )
            return cur.rowcount == 1

    def renew_publication(self, canonical_key: str, worker_id: str) -> bool:
        """Extend only the same unexpired publication, immediately before its next remote step."""
        with self._lock, self._conn:
            self._conn.execute("BEGIN IMMEDIATE")
            now = time.time()
            cur = self._conn.execute(
                """
                UPDATE canonical_tasks SET lease_expires_at = ?, updated_at = ?
                WHERE canonical_key = ? AND worker_id = ? AND status = 'publishing' AND lease_expires_at > ?
                """,
                (now + PUBLICATION_STEP_SECONDS, now, canonical_key, worker_id, now),
            )
            return cur.rowcount == 1

    def finish_publication(
        self, canonical_key: str, worker_id: str, *, outcome: PublicationStatus, pr_number: int | None, branch_name: str,
    ) -> bool:
        with self._lock, self._conn:
            self._conn.execute("BEGIN IMMEDIATE")
            now = time.time()
            row = self._conn.execute(
                """
                UPDATE canonical_tasks
                SET status = CASE WHEN lease_expires_at > ? THEN ? ELSE 'publication_uncertain' END,
                    pr_number = CASE WHEN lease_expires_at > ? THEN ? ELSE pr_number END,
                    branch_name = CASE WHEN lease_expires_at > ? THEN ? ELSE branch_name END,
                    lease_expires_at = NULL, updated_at = ?
                WHERE canonical_key = ? AND worker_id = ? AND status = 'publishing'
                RETURNING status
                """,
                (now, outcome, now, pr_number, now, branch_name, now, canonical_key, worker_id),
            ).fetchone()
            if row is None:
                return False

            confirmed = row["status"] == outcome and outcome != "publication_uncertain"
            self._conn.execute(
                "UPDATE review_steps SET state = ?, pr_number = ?, branch_name = ?, updated_at = ? "
                "WHERE canonical_key = ? AND state = 'publishing'",
                ("awaiting_review" if confirmed else "publication_uncertain", pr_number, branch_name, now, canonical_key),
            )
            return row["status"] == outcome

    def _open_review_row(self) -> sqlite3.Row | None:
        return self._conn.execute(
            f"SELECT * FROM review_steps WHERE state NOT IN {CLOSED_REVIEW_STATES} ORDER BY updated_at LIMIT 1"
        ).fetchone()

    def open_review_step(self) -> ReviewStep | None:
        """The one published change that must be released or dismissed before the next task."""
        with self._lock:
            row = self._open_review_row()
            if row is None:
                return None
            return ReviewStep(**{name: row[name] for name in ReviewStep.__dataclass_fields__})

    def hold_review(self, canonical_key: str, reason: str) -> None:
        """Record why the PR cannot progress and withdraw an earlier acceptance."""
        with self._lock, self._conn:
            self._conn.execute(
                "UPDATE review_steps SET state = 'awaiting_review', reason = ?, head_sha = NULL, receipt = NULL, "
                "updated_at = ? WHERE canonical_key = ? AND state IN ('awaiting_review', 'accepted')",
                (reason, time.time(), canonical_key),
            )

    def accept_review(self, canonical_key: str, head_sha: str, receipt: str) -> bool:
        """True once per accepted head; a repeated delivery changes nothing."""
        with self._lock, self._conn:
            cur = self._conn.execute(
                "UPDATE review_steps SET state = 'accepted', reason = NULL, head_sha = ?, receipt = ?, updated_at = ? "
                "WHERE canonical_key = ? AND (state = 'awaiting_review' OR (state = 'accepted' AND head_sha <> ?))",
                (head_sha, receipt, time.time(), canonical_key, head_sha),
            )
            return cur.rowcount == 1

    def claim_release(self, canonical_key: str, head_sha: str, merge_sha: str, receipt: str) -> bool:
        """Commit the only release attempt for a merge SHA before anything starts."""
        with self._lock, self._conn:
            cur = self._conn.execute(
                "UPDATE OR IGNORE review_steps SET state = 'releasing', reason = NULL, head_sha = ?, merge_sha = ?, "
                "receipt = ?, updated_at = ? WHERE canonical_key = ? AND state IN ('awaiting_review', 'accepted')",
                (head_sha, merge_sha, receipt, time.time(), canonical_key),
            )
            return cur.rowcount == 1

    def finish_release(self, canonical_key: str, merge_sha: str, failure: str | None) -> bool:
        now = time.time()
        with self._lock, self._conn:
            cur = self._conn.execute(
                "UPDATE review_steps SET state = ?, reason = ?, updated_at = ? "
                "WHERE canonical_key = ? AND merge_sha = ? AND state = 'releasing'",
                ("release_failed" if failure else "released", failure, now, canonical_key, merge_sha),
            )
            if cur.rowcount == 1 and failure is None:
                # "linear_sync_required" stays: a release does not do the operator's Linear update.
                self._conn.execute(
                    "UPDATE canonical_tasks SET status = 'released', updated_at = ? "
                    "WHERE canonical_key = ? AND status = 'in_review'",
                    (now, canonical_key),
                )
            return cur.rowcount == 1

    def mark_interrupted_releases(self) -> None:
        """After a restart nobody waits for an unfinished release, so its result is unknown."""
        with self._lock, self._conn:
            self._conn.execute(
                "UPDATE review_steps SET state = 'release_uncertain', reason = 'daemon_restarted', updated_at = ? "
                "WHERE state = 'releasing'",
                (time.time(),),
            )

    def dismiss_review_step(self, canonical_key: str, reason: str) -> bool:
        """An operator's decision to go on without this change; never a running operation."""
        with self._lock, self._conn:
            cur = self._conn.execute(
                f"UPDATE review_steps SET state = 'dismissed', reason = ?, updated_at = ? "
                f"WHERE canonical_key = ? AND state NOT IN {CLOSED_REVIEW_STATES} AND state <> 'releasing' "
                "AND NOT EXISTS (SELECT 1 FROM canonical_tasks AS task "
                "WHERE task.canonical_key = review_steps.canonical_key AND task.status = 'publishing' "
                "AND task.lease_expires_at > ?)",
                (reason, time.time(), canonical_key, time.time()),
            )
            return cur.rowcount == 1

    def renew_execution(self, canonical_key: str, worker_id: str, lease_seconds: int = 3600) -> bool:
        """Extend a live execution claim; an expired owner cannot revive it."""
        now = time.time()
        with self._lock, self._conn:
            cur = self._conn.execute(
                """
                UPDATE canonical_tasks
                SET lease_expires_at = MAX(lease_expires_at, ?), updated_at = ?
                WHERE canonical_key = ? AND worker_id = ? AND status = 'running' AND lease_expires_at > ?
                """,
                (now + lease_seconds, now, canonical_key, worker_id, now),
            )
            return cur.rowcount == 1

    def finish_execution(
        self,
        canonical_key: str,
        worker_id: str,
        status: str,
        *,
        pr_number: int | None = None,
        branch_name: str | None = None,
    ) -> bool:
        """Write the result and release only the current, unexpired claim."""
        now = time.time()
        with self._lock, self._conn:
            cur = self._conn.execute(
                """
                UPDATE canonical_tasks
                SET status = ?,
                    pr_number = COALESCE(?, pr_number),
                    branch_name = COALESCE(?, branch_name),
                    lease_expires_at = NULL,
                    updated_at = ?
                WHERE canonical_key = ? AND worker_id = ? AND status = 'running' AND lease_expires_at > ?
                """,
                (status, pr_number, branch_name, now, canonical_key, worker_id, now),
            )
            return cur.rowcount == 1

    def stats(self) -> dict[str, int]:
        with self._lock:
            total = self._conn.execute("SELECT count(*) FROM canonical_tasks").fetchone()[0]
            events = self._conn.execute("SELECT count(*) FROM processed_events").fetchone()[0]
            rows = self._conn.execute("SELECT status, count(*) FROM canonical_tasks GROUP BY status").fetchall()
            by_status = {r[0]: r[1] for r in rows}
            return {
                "total_tasks": total,
                "processed_events": events,
                "active_workers": self.active_worker_count(),
                **{f"status_{k}": v for k, v in by_status.items()},
            }

    def get_kv(self, key: str) -> Optional[str]:
        with self._lock:
            row = self._conn.execute("SELECT value FROM kv_state WHERE key = ?", (key,)).fetchone()
            return str(row[0]) if row is not None else None

    def quarantine_slack_once(self, key: str, event_json: str) -> bool:
        """Persist the local replay input once, without marking a provider operation attempted."""
        with self._lock, self._conn:
            cur = self._conn.execute(
                "INSERT OR IGNORE INTO kv_state(key, value, updated_at) VALUES (?, ?, ?)",
                (key, event_json, time.time()),
            )
            return cur.rowcount == 1

    def set_kv(self, key: str, value: str) -> None:
        now = time.time()
        with self._lock:
            self._conn.execute(
                """
                INSERT INTO kv_state(key, value, updated_at)
                VALUES (?, ?, ?)
                ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at
                """,
                (key, value, now),
            )
            self._conn.commit()
