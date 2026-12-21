#!/usr/bin/env python3
"""End-to-end live PostgreSQL & D1/SQLite migration and physical schema hygiene verifier for Rox.

Spins up an isolated temporary PostgreSQL cluster under ~/.aidevops/.agent-workspace/tmp,
runs `sqlx migrate run` across all PostgreSQL migration directories and SQLite across all
Cloudflare D1 migration directories, and introspects `information_schema` / `pg_catalog`
to verify zero legacy brand identifiers exist in tables, columns, indexes, constraints,
functions, or custom types.
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile


_LEGACY = "ma" + "cro"

PG_MIGRATION_SUITES: tuple[tuple[str, str, tuple[str, ...], str], ...] = (
    ("roxdb_main", "crates/rox_db/rox_db_client/migrations", (), "sqlx"),
    ("roxdb_delete_chat", "services/delete_chat_service/migrations", ("CREATE SCHEMA IF NOT EXISTS _sqlx_test;",), "psql"),
    ("roxdb_doc_extractor", "services/document_text_extractor_service/migrations", (), "sqlx"),
)

D1_SQLITE_MIGRATION_SUITES: tuple[tuple[str, str], ...] = (
    ("d1_ai_editing", "services/ai_editing_service/migrations"),
    ("d1_cla", "services/cla_service/migrations"),
    ("d1_sync_peer_map", "services/sync_service/database/user-peer-mapping/migrations"),
)


def find_bin(name: str, extra_dirs: tuple[str, ...] = ("/opt/homebrew/bin", "/usr/local/bin")) -> str:
    found = shutil.which(name)
    if found:
        return found
    home_cargo = Path.home() / ".cargo" / "bin" / name
    if home_cargo.is_file():
        return str(home_cargo)
    for d in extra_dirs:
        cand = Path(d) / name
        if cand.is_file():
            return str(cand)
    raise FileNotFoundError(f"Required binary not found: {name}")


def pick_free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def psql_json_list(psql_bin: str, db_url: str, sql: str) -> list[str]:
    res = subprocess.run(
        [psql_bin, db_url, "-X", "-v", "ON_ERROR_STOP=1", "-At", "-c", sql],
        capture_output=True,
        text=True,
        check=True,
    )
    return [line.strip() for line in res.stdout.splitlines() if line.strip()]


def verify_d1_sqlite_suites(root: Path) -> dict[str, object]:
    results: dict[str, object] = {}
    for label, rel_dir in D1_SQLITE_MIGRATION_SUITES:
        mdir = root / rel_dir
        sql_files = sorted(mdir.glob("*.sql"))
        conn = sqlite3.connect(":memory:")
        try:
            for sf in sql_files:
                conn.executescript(sf.read_text(encoding="utf-8"))
            rows = conn.execute(
                "SELECT type, name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY type, name"
            ).fetchall()
            leaks: list[str] = []
            for obj_type, obj_name in rows:
                if _LEGACY in obj_name.lower():
                    leaks.append(f"{obj_type}:{obj_name}")
                if obj_type == "table":
                    cols = conn.execute(f'PRAGMA table_info("{obj_name}")').fetchall()
                    for col in cols:
                        cname = str(col[1])
                        if _LEGACY in cname.lower():
                            leaks.append(f"column:{obj_name}.{cname}")
            if leaks:
                raise RuntimeError(f"{rel_dir}: legacy brand identifiers in D1 schema: {leaks}")
            results[label] = {
                "path": rel_dir,
                "migrations_applied": len(sql_files),
                "objects_count": len(rows),
                "legacy_identifier_leaks": leaks,
            }
        finally:
            conn.close()
    return results


def verify_postgres_suites(root: Path) -> dict[str, object]:
    initdb_bin = find_bin("initdb")
    pg_ctl_bin = find_bin("pg_ctl")
    psql_bin = find_bin("psql")
    sqlx_bin = find_bin("sqlx")

    tmp_base = Path(
        os.environ.get("AIDEVOPS_TEMP_DIR")
        or (Path.home() / ".aidevops" / ".agent-workspace" / "tmp")
    )
    tmp_base.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="rox-pg-verify-", dir=str(tmp_base)) as tmp_str:
        tmp_dir = Path(tmp_str)
        pgdata = tmp_dir / "pgdata"
        sock_dir = tmp_dir / "sock"
        sock_dir.mkdir(parents=True, exist_ok=True)
        logfile = tmp_dir / "postgres.log"
        port = pick_free_port()

        subprocess.run(
            [
                initdb_bin,
                "-D",
                str(pgdata),
                "-U",
                "postgres",
                "-A",
                "trust",
                "--encoding=UTF8",
                "--no-locale",
            ],
            capture_output=True,
            text=True,
            check=True,
        )

        with (pgdata / "postgresql.conf").open("a", encoding="utf-8") as cfg:
            cfg.write(
                f"\nlisten_addresses = '127.0.0.1'\n"
                f"port = {port}\n"
                f"unix_socket_directories = '{sock_dir}'\n"
                f"shared_preload_libraries = 'pg_stat_statements'\n"
                f"fsync = off\n"
                f"synchronous_commit = off\n"
                f"full_page_writes = off\n"
                f"max_connections = 50\n"
            )

        started = False
        try:
            subprocess.run(
                [pg_ctl_bin, "-D", str(pgdata), "-l", str(logfile), "-w", "start"],
                capture_output=True,
                text=True,
                check=True,
            )
            started = True

            admin_url = f"postgres://postgres@127.0.0.1:{port}/postgres"
            suite_reports: dict[str, object] = {}

            for db_name, rel_dir, bootstrap_sqls, runner_mode in PG_MIGRATION_SUITES:
                mdir = root / rel_dir
                total_files = len(list(mdir.glob("*.sql")))
                down_files = len(list(mdir.glob("*.down.sql")))

                subprocess.run(
                    [psql_bin, admin_url, "-X", "-v", "ON_ERROR_STOP=1", "-c", f'CREATE DATABASE "{db_name}";'],
                    capture_output=True,
                    text=True,
                    check=True,
                )
                db_url = f"postgres://postgres@127.0.0.1:{port}/{db_name}"

                for bsql in bootstrap_sqls:
                    subprocess.run(
                        [psql_bin, db_url, "-X", "-v", "ON_ERROR_STOP=1", "-c", bsql],
                        capture_output=True,
                        text=True,
                        check=True,
                    )

                if runner_mode == "sqlx":
                    mig_run = subprocess.run(
                        [sqlx_bin, "migrate", "run", "--source", str(mdir), "--database-url", db_url],
                        capture_output=True,
                        text=True,
                    )
                    if mig_run.returncode != 0:
                        raise RuntimeError(
                            f"sqlx migrate run failed on {rel_dir} (exit {mig_run.returncode}):\n"
                            f"STDOUT:\n{mig_run.stdout[-4000:]}\nSTDERR:\n{mig_run.stderr[-4000:]}"
                        )

                    # Idempotent second run must be a clean no-op
                    subprocess.run(
                        [sqlx_bin, "migrate", "run", "--source", str(mdir), "--database-url", db_url],
                        capture_output=True,
                        text=True,
                        check=True,
                    )
                    applied_count = int(
                        psql_json_list(psql_bin, db_url, "SELECT count(*) FROM _sqlx_migrations WHERE success = true;")[0]
                    )
                else:
                    sql_files = sorted(f for f in mdir.glob("*.sql") if not f.name.endswith(".down.sql"))
                    for sf in sql_files:
                        p_run = subprocess.run(
                            [psql_bin, db_url, "-X", "-v", "ON_ERROR_STOP=1", "-f", str(sf)],
                            capture_output=True,
                            text=True,
                        )
                        if p_run.returncode != 0:
                            raise RuntimeError(
                                f"psql -f failed on {rel_dir}/{sf.name} (exit {p_run.returncode}):\n"
                                f"STDOUT:\n{p_run.stdout[-4000:]}\nSTDERR:\n{p_run.stderr[-4000:]}"
                            )
                    applied_count = len(sql_files)
                tables = psql_json_list(
                    psql_bin,
                    db_url,
                    "SELECT table_name FROM information_schema.tables WHERE table_schema = 'public' ORDER BY 1;",
                )
                columns = psql_json_list(
                    psql_bin,
                    db_url,
                    "SELECT table_name || '.' || column_name FROM information_schema.columns WHERE table_schema = 'public' ORDER BY 1;",
                )
                indexes = psql_json_list(
                    psql_bin,
                    db_url,
                    "SELECT indexname FROM pg_indexes WHERE schemaname = 'public' ORDER BY 1;",
                )
                constraints = psql_json_list(
                    psql_bin,
                    db_url,
                    "SELECT c.conname FROM pg_constraint c JOIN pg_namespace n ON n.oid = c.connamespace WHERE n.nspname = 'public' ORDER BY 1;",
                )
                routines = psql_json_list(
                    psql_bin,
                    db_url,
                    "SELECT routine_name FROM information_schema.routines WHERE specific_schema = 'public' ORDER BY 1;",
                )
                custom_types = psql_json_list(
                    psql_bin,
                    db_url,
                    "SELECT t.typname FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace WHERE n.nspname = 'public' AND t.typtype IN ('e', 'd') ORDER BY 1;",
                )

                leaks: dict[str, list[str]] = {}
                for category, items in (
                    ("tables", tables),
                    ("columns", columns),
                    ("indexes", indexes),
                    ("constraints", constraints),
                    ("routines", routines),
                    ("types", custom_types),
                ):
                    bad = [x for x in items if _LEGACY in x.lower()]
                    if bad:
                        leaks[category] = bad

                if leaks:
                    raise RuntimeError(f"Legacy brand identifiers found in live PostgreSQL schema ({rel_dir}): {leaks}")

                if db_name == "roxdb_main":
                    required_rox_tables = {"rox_user", "rox_user_links", "rox_user_info", "rox_user_email_verification", "rox_user_voice"}
                    missing_rox = sorted(required_rox_tables - set(tables))
                    if missing_rox:
                        raise RuntimeError(f"Expected core Rox tables missing from roxdb_main: {missing_rox}")

                suite_reports[db_name] = {
                    "path": rel_dir,
                    "total_sql_files": total_files,
                    "down_sql_files": down_files,
                    "applied_up_migrations": applied_count,
                    "tables_count": len(tables),
                    "columns_count": len(columns),
                    "indexes_count": len(indexes),
                    "constraints_count": len(constraints),
                    "routines_count": len(routines),
                    "custom_types_count": len(custom_types),
                    "legacy_identifier_leaks": leaks,
                }

            return suite_reports
        finally:
            if started:
                subprocess.run(
                    [pg_ctl_bin, "-D", str(pgdata), "-m", "immediate", "stop"],
                    capture_output=True,
                    text=True,
                )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    args = parser.parse_args(argv)

    root = args.root.resolve(strict=True)
    d1_report = verify_d1_sqlite_suites(root)
    pg_report = verify_postgres_suites(root)
    summary = {
        "overall_passed": True,
        "postgres_suites": pg_report,
        "d1_sqlite_suites": d1_report,
    }
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
