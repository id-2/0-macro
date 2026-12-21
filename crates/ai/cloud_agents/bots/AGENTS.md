# bots

The bot entity (models, persistence, user or team ownership, HTTP and AI-tool
adapters) and the `bot.created` / `bot.updated` / `bot.deleted` events on the
`macro.bots` topic (wire schema in [README](README.md)). `core/src/profile_fanout.rs`
(feature `realtime`, run by DSS) pushes a changed profile as `bot_profile_changed`.
Sessions and channel triggers live in `crates/ai/sessions/agent_session` and
`crates/comms/channel_bots`. Layers: [`core`](core/AGENTS.md), [`inbound`](inbound/AGENTS.md), [`outbound`](outbound/AGENTS.md).

## Checks

- `cargo test -p bots_core -p bots_inbound -p bots_outbound --features realtime` (`SQLX_OFFLINE` unset).

## Gotchas

- Agent create, update and patch persist `has_agent = true` atomically with the
  configuration; mention dispatch gates on it for every harness.
- `PATCH /agents/{id}` and the `ConfigureAgent` tool share `patch_agent`; `PUT`
  replaces the whole agent, ownership included.
- Create and update hold the chosen harness's row `FOR SHARE` and refuse a
  deleted one (`HarnessRemoved`) or an agent teammate's computer
  (`AgentTeammateComputer`).
- A personal bot is an agent a user owns on the built-in runtime
  (`models::is_personal_agent`). The `agent_configs_set_kind` trigger stores it
  in `agent_configs.kind` and copies it to `bots.personal`; never write either.
- A personal bot runs on `PERSONAL_BOT_MODEL`, whatever its row says.
  `Agent.default_model` is `None` for it: runtimes read `Agent::run_model`, and
  nothing sent to a client may name that model. `PUT` ignores a model or
  runtime for one, `PATCH` refuses it.
- An owner's personal bots have distinct handles, ignoring case, and at most
  `MAX_PERSONAL_BOTS` can be created. Every write that adds one or changes its
  handle goes through `pg_bots_repo/personal_bots.rs`, which holds a lock on
  the owner until it commits.
- `DefaultBots::ensure_default_bot` runs at signup and on `POST /bots/default`.
  The `default_bots` row, not the bot, says it was given: a deleted one stays
  deleted, and a chat unpinned after it finished stays unpinned.
- Soft-deleting a harness unbinds its agents; a Macro computer's release deletes
  them through the trusted `HarnessAgentDeletion::delete_harness_agents`, which
  has no caller check and must never become a route.
- Token-minting routes (`POST /bots/{id}/tokens`,
  `POST /channels/{id}/bots/scoped`) refuse an agent's program
  (`rox_authorization::is_program_run`): the response carries the secret.
- Team admins may delete team agents; other team bots need the creator or the
  team owner.
- Kafka events key on the bare bot UUID. `bot.updated` describes the requested
  patch, not a snapshot: consumers that need state read the bot.
- A mutation that changes which bots are in a channel calls
  `announce_bot_membership` after commit.
- A new surface or audience that shows a bot's name or picture must be added to
  `bot_audience`, or those viewers miss live updates.

Docs: [bots guide](../../../../docs/guides/bots.md).
