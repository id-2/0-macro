# skills_inbound

The inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core. Family guide: [`skills`](../AGENTS.md).

## Map

- `axum_router`: HTTP adapter: `GET /skills` lists or searches the caller's skills, built-in ones included, and `GET /skills/{i…
- `toolset`: Toolset inbound adapter for skills.

## Gotchas

- A program that turns a skill on for a bot leaves a proposal for the bot's
  owner only where the host called `SkillRouterState::with_proposals`; without
  it the request is just refused.
