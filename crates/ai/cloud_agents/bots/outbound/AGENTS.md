# bots_outbound

The outbound adapters behind the core's ports: storage, queues and external clients. Family guide: [`bots`](../AGENTS.md).

## Map

- `action_modes`: Postgres store of action modes, grants, requests and external actions.
- `approved_changes`: Making a change to a bot's skills or routines once its owner approved it.
- `browser_access`, `browser_access_kms`: Sites, sealed logins and presence of bots' browsers; without a key no login is stored.
- `browser_sessions`: Open browsers, what bots asked their owners in them, and sites that wait for a sign-in.
- `connection_gateway_profiles`: Connection-gateway publisher for changed bot profiles.
- `personal_settings`: A personal bot's modes, skills and proposals together, for `ListAgents`.
- `pg_bots_repo`: Postgres bot repository.
- `routine_holds`: What pausing, resuming and deleting a bot does to its routines.
