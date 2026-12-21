# bots_inbound

The inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core. Family guide: [`bots`](../AGENTS.md).

## Map

- `axum_router`: Axum router for bot management; `axum_router/changes` answers proposals and pauses, resumes and deletes bots.
- `browser_access`: Axum router for the sites and logins of a personal bot's browser.
- `channel_webhook_router`: Axum router for channel-scoped bot webhooks.
- `profile_consumer`: Kafka consumer pushing changed bot profiles to web clients.
- `toolset`: AI tools for managing bots.
