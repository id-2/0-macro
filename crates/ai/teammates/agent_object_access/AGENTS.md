# agent_object_access

Graded agent access to a person's objects: `hidden < discover <
read_metadata < read_fragment < read_content < modify`, plus an orthogonal
`external_model` flag, per-kind defaults, per-object standing levels,
task-scoped grants from approved requests, and a content-free denial log.
Design: [`docs/design/agent-object-access.md`](../../../../docs/design/agent-object-access.md).

## How it works

`core/src/policy.rs` (`decide`) is the only decision; `core/src/service.rs`
loads what the agent holds, decides, logs refusals, validates and answers
requests, and reads through approved ones (`read_requested`). `outbound`
stores it and reads tasks (`tasks.rs`) and people's objects (`contents.rs`).
`inbound/src/router.rs`, hosted by document_storage_service:
`/agent-object-access/agent/requests` (agent's own user API key; asks its
responsible human) and
`/agent-requests/object-access/{requests,defaults,grants,denials}` (the
person's session; their own rows only).

Standing levels are enforced outside this crate, by
`agent_object_floor.rs` in `entity_access_outbound` (opening, lists, search)
and by `find_key_owner` in `rox_authorization_outbound` (account-manager
credentials).

## Gotchas

- `agent_object_floor.rs` restates the standing part of `decide` in SQL;
  change them together.
- `ObjectContents` checks ownership, not access: `check` before every read.
- Every agent's model is external, so content needs `external_model`
  wherever it is read.
- No default row means `read_content` with `external_model`: existing agents
  keep their access until the person lowers it. Never backfill rows.
- A storage error from `check` is a refusal, never a fallback to allow.
- Never log or trace a request's reason, object content or selector text
  beyond kinds, needs and reasons.

## Checks

- `cargo test -p agent_object_access_core -p agent_object_access_inbound -p agent_object_access_outbound`
  (`SQLX_OFFLINE` unset).
