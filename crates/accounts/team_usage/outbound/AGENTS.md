# team_usage_outbound

The outbound adapters behind the core's ports: storage, queues and external clients. Family guide: [`team_usage`](../AGENTS.md).

## Map

- `pg_team_usage_repo`: PostgreSQL implementation of the `TeamUsageRepo`
  port; `pg_team_usage_repo/consumption` reads the owner's report.
