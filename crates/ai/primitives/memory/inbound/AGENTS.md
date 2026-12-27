# memory_inbound

The inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core. Family guide: [`memory`](../AGENTS.md).

## Map

- `axum_router`; `entries`: Memory as separate entries, the user's general memory and an agent's own.
- `toolset`: Memory edits, the user's general memory and the running agent's own, and authorized professional activity reads.
