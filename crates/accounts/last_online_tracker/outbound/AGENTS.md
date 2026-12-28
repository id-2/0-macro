# last_online_tracker_outbound

The outbound adapters behind the core's ports: storage, queues and external clients. Family guide: [`last_online_tracker`](../AGENTS.md).

## Map

- `pg_team_seen_repo`: PostgreSQL implementation of [`TeamSeenRepo`] (feature `postgres`).
- `redis`: Redis implementation of [LastOnlineRepo]
- `time`: Default implementation of [SystemTime]
