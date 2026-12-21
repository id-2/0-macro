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
- Only the owner in person changes a personal bot. A route or tool that changes
  a bot asks `proposals::BotChangeGate::hold_for_owner` first; `BotService`
  itself checks no caller. A program (`is_program_run`, and every bot, harness
  or internal credential and AI tool call) gets a proposal and a 403 or a tool
  error that says so. Team agents, and private agents on other runtimes, are
  never held back.
- A proposal applies only while its object has the version it was made against
  (`bots.updated_at` for an edit). Applying takes the same checks as the
  owner's own change; the limit and the handle are checked then, not before.
- An approved skill or routine change goes through the domain that owns it, as
  the owner in person (`outbound/src/approved_changes.rs`), so it meets the same
  plan limit, dry run and connection rules as a tap in the app. A route that
  refuses a program such a change answers 403 with `BotChangeProposed`.
- `KeyedPersonalBots` creates a bot under an id its caller chose, for installs
  that are repeated. Never take that id from a request.
- A program may pause a bot; only its owner resumes or deletes it. Anything
  with an effect outside the bot's own chat checks `lifecycle::BotPauses::is_paused`
  right before it acts, which is also true of a deleted bot.
- Deleting a user's own agent soft-deletes it and opens a `bot_deletions` row in
  one transaction; document storage then stops its runs, archives its chats and
  runs each `BotCleanupStep`, again every minute until all succeeded. A domain
  that stores something for a bot adds its step in
  `services/document_storage_service/src/bot_changes.rs`.
- `DefaultBots::ensure_default_bot` runs at signup and on `POST /bots/default`.
  The `default_bots` row, not the bot, says it was given: a deleted one stays
  deleted, and a chat unpinned after it finished stays unpinned.
- What a personal bot does goes by its owner's action modes (`core/src/action_modes.rs`).
  Types of action, the fixed list left to the owner and the decision are
  `ai_toolset::action_policy`; a new tool or SDK write needs an entry there
  (`agent_harness_service`'s `action_modes` tests fail without one) or it is
  asked about every time. Tools ask in `agent_inmem`'s `OwnerApprovalGate`, code
  in `agent_correlation_inbound::propagate`, before the handler.
- A host that serves documents gives its action modes the bots' skill sets
  (`with_turned_off_skills`), or a bot opens a skill turned off for it by its id.
- Never cache modes or grants: a revoked grant stops the next action. An approval
  is for one digest, one time, 24 hours. `Permit`s must pass `begin`, which
  records the action first.
- Only a person's own session widens a mode, revokes a grant or approves.
- What the profile shows its owner, the bot can read: a new setting goes into
  `ListAgents` (`core/src/personal_settings.rs`) or gets an SDK method. The
  model never does.
- No browser runtime is connected. The browser tools of `rox.agent-browser` stay
  unlisted until one is attached to the platform's `ToolDispatcher`, and logins
  are stored only when document storage has `BOT_BROWSER_LOGIN_KMS_KEY_ID`.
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
