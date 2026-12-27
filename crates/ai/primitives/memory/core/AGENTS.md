# memory_core

The domain: models, ports and services. No I/O. Family guide: [`memory`](../AGENTS.md).

## Map

- `bot_memory`: What a user's own agent remembers, kept as separate entries that no other agent can read.
- `models`: Persisted memory components and calendar periods.
- `ports`
- `service`: Compose persisted context; only explicit edits and scheduled jobs can write it.
