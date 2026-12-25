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

A need checked through `AgentObjectAccess::check` is allowed when any one
holding allows it. A refusal is logged with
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

## Enforcement

A standing level below `read_content` closes the object to the agent
wherever a person's share would open it:

| Path | Below `read_content` |
| --- | --- |
| Opening a document or email thread (`entity_access_outbound`) | Refused, as if not shared; logged as a trace event with the id and level. |
| Soup lists | `hidden` is left out. `discover` and up is a placeholder in a plain list by time (the update time only from `read_metadata`), and left out of filtered, grouped, name- or property-sorted, frecency, touched, notified and attention lists, where being listed says something about the content. |
| Search and block search | Left out: a match reveals content. |
| Knowledge base (`kb_outbound`) | Records, files, search, smart groups and links leave it out; edits are refused as not found. |
| Folder contents and tree, history, unread marks | Left out. |
| An account-manager credential (`rox_authorization_outbound`) | The whole credential stops, because it acts as the person and later checks cannot see the agent. It works again once nothing is kept from the agent. |

An email thread is read whole, so one withheld message withholds its thread.
A document saved from an attachment follows its message. A mailbox's levels
are those of the account the mailbox belongs to, not of its delegates. Tasks
are stored as documents but are another kind of object, so levels leave them
alone. If levels cannot be read, or reading them takes over five seconds, the
read fails.

Not enforced yet:

- An approved request opens nothing: no route reads through it.
- `external_model` is stored and shown but blocks nothing.
- Refusals on the paths above are not in the person's denial log.
- `labels`, `has_attachments` and `size` are not shown at `read_metadata`.
- Counts of grouped lists and of knowledge base groups still include withheld
  objects.
- A manager credential stops only for what its own person withholds. Through
  it an agent can still read what another person shared with that person but
  keeps from the agent; stopping it for that would let anyone who shares an
  object switch off someone else's assistant.
- Email previews of delegated inboxes do not read levels. Agents are not
  given inboxes to delegate today.

## Rollout

1. Model, storage and policy.
2. Agent request and owner answer routes (`POST
   /agent-object-access/agent/requests`, `GET …/requests/{id}`; `GET
   /agent-requests/object-access/requests`, `POST …/{id}/approve|deny`,
   `PUT …/defaults`, `GET …/denials`). Requests go to the agent's
   responsible human, whose objects the agent works with.
3. The request card in `apps/web/src/features/agent-requests`.
4. Standing levels on the shared read paths for email and documents (see
   Enforcement).
5. Reads through an approved request: a route that serves the granted
   fragment or content for its task, calls `check`, and records refusals in
   the person's log.
6. The `external_model` check in the agent runtime before content enters a
   model call.
7. The remaining entities, one at a time.
