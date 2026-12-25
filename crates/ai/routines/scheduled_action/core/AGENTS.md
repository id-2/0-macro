# scheduled_action_core

The domain: models, ports and services. No I/O. Family guide: [`scheduled_action`](../AGENTS.md).

## Map

- `appearance`: A routine appearance write and its history policy.
- `block_reasons`: What keeps a personal bot's routine from running while its owner has it on, and adding or clearing it for a routine, a bot or an owner.
- `bot_limits`: Holds personal bots' runs to their owner's daily limit, and stops and resumes their routines as it runs out and starts again.
- `catalog`: The routine catalog as clients offer it: each of Macro's routines with its trigger in the owner's time zone, a…
- `code_check`: Code steps are type-checked against the SDK and the step contract before a routine is saved, and the saved tas…
- `code_upgrade`: Bring a routine's code to the SDK the executor has now, before a run uses it.
- `confirmed_plan`: Runs the two-step plan a routine's owner confirmed, once per confirmation, as an ordinary run by hand.
- `drafts`: AI drafts a routine, or one step of one, from a person's words.
- `dry_run`: Trying a bot's routine out: what it would do outside Rox is drafted, and a person's successful trial lets it be switched on. A sub-routine made in a run of a tried routine needs none (`service/bot_binding.rs`).
- `event_rollout`: Who may use event triggers, decided per routine owner by a PostHog flag.
- `event_runs`: Durable event-run contracts.
- `event_trigger`: Routine-owned event eligibility and exact selector matching.
- `execution`
- `initiative`: Lets a personal bot look around with read-only tools each working morning and post proposals in its chat.
- `knob_entities`: The items a routine's entity knobs name, checked as its owner: on save, so a routine never stores one they can…
- `lambda`: Tracked, cancellable cron actions implemented by Rust closures.
- `missing_apps`: Lets a bot's routine run again once its owner connected every app it requires.
- `models`
- `ports`
- `program_runner`: Run a routine's program: its steps in order, running code and handing off to its agent.
- `run_lifecycle`: One run per firing, the actions a run took outside Macro, putting off a bot's run that only other runs' reservations refuse, and stopping a bot's routine that keeps failing.
- `task_plan`: Previews a task's plan in one model call without tools: a question, a blocked reason or steps. Stores nothing.
- `waiting_runs`: Bots' runs that wait for their owner's approval, and going on with them once it is given or too late.
- also: `read_service`, `routine_limit`, `run_stops`, `service`, `suggestions`, `target_runner`, `target_validation`, `templates`, `trace_context`
