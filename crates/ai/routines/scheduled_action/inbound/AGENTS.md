# scheduled_action_inbound

The inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core. Family guide: [`scheduled_action`](../AGENTS.md).

## Map

- `axum_router`
- `bot_limit_router`: A user's daily limit for their bots, their bots' caps, and what an automation's runs cost.
- `draft_job_router`: Background routine drafts over HTTP: start one, list and read them, and cancel or discard one.
- `draft_router`
- `event_run_worker`: Bounded continuous event dispatch.
- `initiative_router`: Whether a user's bot looks for things to propose on its own.
- `kafka_consumer`: Durable event intake, independent of routine execution.
- `suggestion_router`
- `task_dates`: Routines' "Task is due" and "Task starts" triggers: each task date the timer fires enters event admission as a…
- `task_plan_router`: Previews a task's plan when a person asks for one.
- `template_router`
- `swagger`
