# bots_outbound

The outbound adapters behind the core's ports: storage, queues and external clients. Family guide: [`bots`](../AGENTS.md).

## Map

- `approved_changes`: Making a change to a bot's skills or routines once its owner approved it.
- `connection_gateway_profiles`: Connection-gateway publisher for changed bot profiles.
- `pg_bots_repo`: Postgres bot repository.
- `routine_holds`: What pausing, resuming and deleting a bot does to its routines.
