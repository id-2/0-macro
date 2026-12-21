# scheduled_action

Routines: scheduled and event-triggered automations (cron, one-off, Kafka and
Jev-gated events) that run code and agent steps, plus run history, drafting,
suggestions, templates and sub-routines. No binary:
`services/agent_harness_service/src/scheduling.rs` hosts it. Check `TODO.md`
before treating a gap as unintentional. Layers: [`core`](core/AGENTS.md), [`inbound`](inbound/AGENTS.md), [`outbound`](outbound/AGENTS.md).

## Checks

- `cargo test -p scheduled_action_core -p scheduled_action_inbound -p scheduled_action_outbound` (`SQLX_OFFLINE` unset).
- Drafting quality: the bench in [bench/README.md](bench/README.md).

## Gotchas

- A new configuration field needs `#[serde(default)]` in
  `ActionConfiguration`, an `Option` in `ActionConfigurationUpdate` that keeps
  the stored value, and every query in `pg_scheduled_action_repo.rs` plus the
  event-run claim in `pg_event_run_repo.rs`, which builds its own
  `ScheduledAction`.
- `EventReference` rejects unknown keys, and one unreadable row fails a whole
  page of pending runs on an older replica. Write a new key only when set, and
  flag a new event name on only once every replica knows it.
- Loop guards (`event_runs/admission.rs`): a routine's or its owner's agent's
  writes never start it; automated events are capped (`AutomatedRunBudget`).
- Only a person makes a routine write as its owner
  (`dangerously_operate_as_user`): programs get `OwnerIdentityNeedsPerson`, and
  model rewrites never touch such code.
- `enabled` is only what the owner wants. A personal bot's routine runs when it
  is on and `block_reasons` is empty: change those through `BotRoutines`, never
  by switching the routine off. Every poll, claim and event query checks both.
- Every paid run passes one gate, `BotLimitGate`: a personal bot's routine is
  held to its owner's daily limit (no consent, `enabled` never touched), any
  other to its sponsorship. Never call the sponsorship gate around it. What a
  bot's run may spend is `scheduled_action_run.reserved_micros`, set under a
  lock on the owner; add a way to start a bot's run only through the gate.
- A personal bot's routine is saved off and awaiting a dry run, whoever saves
  it, and again whenever its steps or trigger change. A person's own successful
  trial of the current definition (`DefinitionDigest`) lifts that; a program's
  never does. In a dry run every outside action becomes a draft.
- A program may create a personal bot's routine and switch it off. All it
  leaves to the owner goes through `needs_owner` in
  `core/src/service/bot_binding.rs`.
- A bot's run that needs its owner's approval ends its turn and waits
  (`waiting_runs`): it holds its routine's slot without a process, goes on in
  the same session once answered, and expires without counting as a failure.
- A bot's own initiative (`initiative`) isn't a routine. What it can't do is
  decided by its toolset (`READ_TOOLS` in the harness's
  `scheduling/initiative.rs`), never by action modes: add only tools that read.
- Before a run does something outside Macro, call `RunLog::record_external_action`:
  a repeat of that firing then fails instead of doing it twice.
- Reads and writes are owner-scoped: no grant is a 401, another owner's routine
  a 404. Inbox delegation and audience rules are never access grants.
- An event starts a run only through its owner's relationship with the entity
  (`outbound/event_access.rs`), never a public link or an unjoined public
  channel; admission and dispatch both check it (`tests/event_routines.rs`).
- Postgres text and `jsonb` can't hold U+0000: saving refuses it, and new
  `jsonb` writes of run or agent output go through `outbound/stored_json.rs`.
- The active-routine cap takes a per-owner advisory lock and a bounded count on
  `scheduled_action_active_owner_idx`; only writes that activate are checked.
- A past `once` trigger runs on save unless the stored routine consumed it, so
  edits and re-enabling never re-run it.
- Stops reach every instance through Postgres `NOTIFY`; one sent while a
  listener reconnects is lost. `template_id` is a plain pointer, not a foreign key.
- Dispatchers log a refused run's kind and app count only (app names are config).
- Routine usage reads (`core/src/usage.rs`) stop at a row budget per path;
  keep it, or a routine running every few minutes reads hundreds of thousands
  of `ai_usage` rows per request.

## Related

- [Suggestions runbook](../../../../docs/runbooks/routine-suggestions.md),
  [GitHub App setup](../../../integrations/github/README.md), `crates/email/AGENTS.md` (labels)
