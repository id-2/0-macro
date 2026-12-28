# home_layouts_outbound

The outbound adapters behind the core's ports: storage, queues and external clients. Family guide: [`home_layouts`](../AGENTS.md).

## Map

- `pg_home_layouts_repo`: PostgreSQL implementation of the `HomeLayoutsRepo` port, and the installation default's read and write for a caller's transaction.
- `pg_home_widgets_repo`: PostgreSQL implementation of the `HomeWidgetsRepo` port.
