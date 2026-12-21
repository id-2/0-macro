# ai_usage_inbound

The inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core. Family guide: [`ai_usage`](../AGENTS.md).

## Map

- `axum_router`: Admin-only HTTP API for querying AI cost and re-pricing models.
- `bot_spend_router`: What one of the caller's bots spent, by day and by automation.
- `models`: HTTP representations of usage.
