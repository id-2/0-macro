# Graded agent access to a person's objects

An agent may know that one of a person's objects exists without reading it,
ask for the one fragment a task needs, and read it only for that task.
Sending what it read to an external model is a separate permission. Human
sharing (`View | Comment | Edit | Owner`) is unchanged; this applies to
agents only and is enforced on the server.

Code: `crates/ai/teammates/agent_object_access` (policy in
`core/src/policy.rs`, storage in `outbound/src/lib.rs`), tables in
`20261223019800_agent_object_access.sql`.

## Levels

Lowest first; each includes the ones below it.

| Level | The agent gets |
| --- | --- |
| `hidden` | Nothing: the object is left out of lists and searches. |
| `discover` | Id, type and a placeholder title. |
| `read_metadata` | Its kind's allow-listed properties only (below). |
| `read_fragment` | One selected fragment. |
| `read_content` | All of its content. |
| `modify` | Change it. |

`external_model` is a flag beside the level, not a level: content the agent
may read goes to an external model only when the holding that lets it read
that content also carries the flag. The flag alone exports nothing.

## Entities and allow-lists

The first entities are email messages and documents; tasks, notes, channel
messages and agent results follow.

| Kind | `read_metadata` fields |
| --- | --- |
| `email_message` | `id`, `type`, `date`, `labels`, `has_attachments` |
| `document` | `id`, `type`, `updated_at`, `size` |

Subjects, senders, titles and bodies are content and stay out; titles are
placeholders below `read_content`.

## Fragment selectors

| Kind | Selector |
| --- | --- |
| `email_message` | `{"part": "body"}` or `{"part": "attachment", "attachment_id": "…"}` |
| `document` | `{"range": {"start": 0, "end": 120}}`, character offsets, end exclusive, at most 100,000 characters |

A granted document range covers every range inside it; an email selector
covers exactly itself. Offsets name characters of the document as it is
when read; the enforcement slice for documents must bind a range grant to
the revision the person approved, so an edit cannot move other text under
it.

## What the agent holds on an object

1. Standing level: the object's untasked grant if the person set one, else
   the person's default for the agent and kind, else `read_content` with
   `external_model` (what agents had before graded levels).
2. Task grants: each approved request adds its level, fragment and flag for
   its task only, until it expires or is revoked.

A need is allowed when any one holding allows it. A refusal is logged with
the agent, object, need, task and reason (`below_level`, `outside_task`,
`external_model`) and never any content; if it cannot be logged, or storage
fails, the caller treats the need as refused.

## Existing agents

No default row means the agent keeps `read_content` with `external_model`, so
existing agents' access to email and documents is unchanged until the person
lowers it. The migration adds no rows, so there is nothing to backfill or to
race with agents created during the deploy.

## Requests

An agent asks the person for a level on one object, for one task, with a
reason (its untrusted text, shown quoted, never logged). One open request per
agent, object, level and task; unanswered requests lapse after 24 hours.
Approving records the grant in the same transaction as the answer; only the
person asked can answer.

## Rollout

1. Model, storage and policy.
2. Agent request and owner answer routes (`POST
   /agent-object-access/agent/requests`, `GET …/requests/{id}`; `GET
   /agent-requests/object-access/requests`, `POST …/{id}/approve|deny`,
   `PUT …/defaults`, `GET …/denials`). Requests go to the agent's
   responsible human, whose objects the agent works with.
3. The request card in `apps/web/src/features/agent-requests`.
4. Enforcement on the agent read paths for email and documents: listing and
   search filter by `discover`, metadata reads project the allow-list,
   fragment and content reads check their need.
5. The `external_model` check in the agent runtime before content enters a
   model call.
6. The remaining entities, one at a time.
