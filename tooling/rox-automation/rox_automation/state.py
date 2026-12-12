"""Durable SQLite (WAL) store for webhook idempotency, Slack<->Linear<->GitHub correlation, and single-worker leases."""

from __future__ import annotations

import os
import sqlite3
import threading
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Optional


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


class AutomationStore:
    """Thread-safe SQLite store guaranteeing idempotent event ingestion and single-worker locks."""

    def __init__(self, db_path: str) -> None:
        self.db_path = db_path
        if db_path != ":memory:":
            Path(db_path).parent.mkdir(parents=True, exist_ok=True)
        self._lock = threading.RLock()
        self._conn = sqlite3.connect(db_path, check_same_thread=False)
        self._conn.row_factory = sqlite3.Row
        with self._lock:
            self._conn.execute("PRAGMA journal_mode=WAL;")
            self._conn.execute("PRAGMA foreign_keys=ON;")
            self._conn.execute("PRAGMA busy_timeout=5000;")
            self._init_schema()
        if db_path != ":memory:" and os.path.exists(db_path):
            os.chmod(db_path, 0o600)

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

    def try_claim_github_mirror(
        self,
        *,
        canonical_key: str,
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
                WHERE status = 'queued' AND github_issue_number IS NULL
                """,
                (canonical_key, source, linear_issue_id, linear_identifier, branch_name,
                 slack_channel, slack_ts, now, now),
            )
            return cur.rowcount == 1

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
                if existing.status != "creating" or (github_issue_number is None and status != "needs_human"):
                    status = existing.status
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
        """Atomically claim a canonical task for execution if not already running/completed/in_review."""
        now = time.time()
        with self._lock:
            self._conn.execute("BEGIN IMMEDIATE")
            try:
                active = self._conn.execute(
                    "SELECT count(*) AS c FROM canonical_tasks WHERE status = 'running' AND (lease_expires_at IS NULL OR lease_expires_at > ?)",
                    (now,),
                ).fetchone()["c"]
                if int(active) >= max_concurrent:
                    self._conn.rollback()
                    return False

                row = self._conn.execute(
                    "SELECT status, lease_expires_at FROM canonical_tasks WHERE canonical_key = ?",
                    (canonical_key,),
                ).fetchone()
                if row is None:
                    self._conn.rollback()
                    return False

                st = row["status"]
                lease_exp = row["lease_expires_at"]
                claimable = st in ("queued",) or (st == "running" and lease_exp is not None and lease_exp <= now)
                if not claimable:
                    self._conn.rollback()
                    return False

                self._conn.execute(
                    """
                    UPDATE canonical_tasks
                    SET status = 'running', worker_id = ?, lease_expires_at = ?, updated_at = ?
                    WHERE canonical_key = ?
                    """,
                    (worker_id, now + lease_seconds, now, canonical_key),
                )
                self._conn.commit()
                return True
            except Exception:
                self._conn.rollback()
                raise

    def finish_execution(
        self,
        canonical_key: str,
        status: str,
        *,
        pr_number: int | None = None,
        branch_name: str | None = None,
    ) -> None:
        now = time.time()
        with self._lock:
            self._conn.execute(
                """
                UPDATE canonical_tasks
                SET status = ?,
                    pr_number = COALESCE(?, pr_number),
                    branch_name = COALESCE(?, branch_name),
                    lease_expires_at = NULL,
                    updated_at = ?
                WHERE canonical_key = ?
                """,
                (status, pr_number, branch_name, now, canonical_key),
            )
            self._conn.commit()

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
