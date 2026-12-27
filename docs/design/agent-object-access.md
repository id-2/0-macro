# Graded agent access to a person's objects

An agent may know that one of a person's objects exists without reading it,
ask for the one fragment a task needs, and read it only for that task.
Sending what it read to an external model is a separate permission. Human
sharing (`View | Comment | Edit | Owner`) is unchanged; this applies to
agents only and is enforced on the server.

Code: `crates/ai/teammates/agent_object_access` (policy in
`core/src/policy.rs`, reads in `core/src/contents.rs`, storage in
`outbound/src/lib.rs`), tables in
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

Whatever an agent reads enters its conversation, and every agent's model is
external today, on hosted and self-hosted computers alike. So the flag is
checked where content is read, and content without it is refused there: later
the conversation no longer tells which object a text came from. An executor
that keeps content inside Rox would replace that constant with a fact about
where the agent runs.

## Entities and allow-lists

The first entities are email messages and documents; tasks, notes, channel
messages and agent results follow.

| Kind | `read_metadata` fields |
| --- | --- |
| `email_message` | `id`, `type`, `date`, `labels`, `has_attachments` |
| `document` | `id`, `type`, `updated_at` |

Subjects, senders, titles and bodies are content and stay out; titles are
placeholders below `read_content`.

## Fragment selectors

| Kind | Selector |
| --- | --- |
| `email_message` | `{"part": "body"}` or `{"part": "attachment", "attachment_id": "…"}` |
| `document` | `{"range": {"start": 0, "end": 120}}`, character offsets, end exclusive, at most 100,000 characters |

A granted document range covers every range inside it; an email selector
covers exactly itself. Offsets name characters of the document as it is
when read, so a request stores a SHA-256 of the text its range selected, and
a read whose text no longer matches is refused as `changed`: an edit cannot
move other text under an approved range.

## What the agent holds on an object

1. Standing level: the object's untasked grant if the person set one, else
   the person's default for the agent and kind, else `read_content` with
   `external_model` (what agents had before graded levels).
2. Task grants: each approved request adds its level, fragment and flag for
   its task only, until it expires or is revoked.

A standing level only ever covers what is shared with the agent. A task grant
covers one of the person's own objects, shared or not.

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
person asked can answer. The task must be an open one assigned to the agent.
An object that is not the person's, or is `hidden` from the agent, answers
`not_found` either way, so asking tells nothing.

## Reading through an approved request

`POST /agent-object-access/agent/requests/{id}/read` with `{"taskId": "…"}`
returns exactly what was approved: nothing but the object's id, its
allow-listed properties, the fragment, or all of its text. The agent says
which task it works on, because no run carries a verified task; the server
confirms that it is open and assigned to the agent, and that it is the
request's task. So an approval ends when its task is closed or reassigned. An
agent with several open tasks can name any of them: what it cannot do is use
an approval after that task, or for a task that is not its own.

Only task grants open the read (`decide_approved`). The standing level has no
say: the object may never have been shared with the agent, and an agent
without a level holds all content, which would outlive the approval.

`below_level`, `outside_task` and `external_model` are refusals (403) and are
logged. `changed` (409) means the range was edited: ask again. `no_text` (422)
means there is nothing to read as text: only Markdown, extracted PDF and DOCX
text, message bodies without the quoted replies, and attachments saved as such
documents have it. The grant is checked again after the text is read, so a
revocation during a slow read wins.

## Enforcement

A standing level below `read_content`, or content without `external_model`,
closes the object to the agent wherever a person's share would open it. With
only the flag missing, the agent holds `read_metadata`:

| Path | Below `read_content` |
| --- | --- |
| Opening a document or email thread (`entity_access_outbound`) | Refused, as if not shared, and logged for the owner. |
| Soup lists | `hidden` is left out. `discover` and up is a placeholder in a plain list by time (the update time only from `read_metadata`), and left out of filtered, grouped, name- or property-sorted, frecency, touched, notified and attention lists, where being listed says something about the content. |
| Search and block search | Left out: a match reveals content. |
| Knowledge base (`kb_outbound`) | Records, files, search, smart groups and links leave it out; opening and edits are refused as not found, and logged for the owner. |
| Folder contents and tree, history, unread marks | Left out. |
| An account-manager credential (`rox_authorization_outbound`) | The whole credential stops, because it acts as the person and later checks cannot see the agent. It works again once nothing is kept from the agent. |

An email thread is read whole, so one withheld message withholds its thread.
A document saved from an attachment follows its message. A mailbox's levels
are those of the account the mailbox belongs to, not of its delegates. Tasks
are stored as documents but are another kind of object, so levels leave them
alone.

A refusal on these paths is logged once an hour for the same agent, object
and reason, because agents retry; a thread's names the message that closed
it. Leaving an object out of a list or a search refuses nothing and is not
logged. A refusal that cannot be logged still refuses.

If levels cannot be read, or reading them takes over five seconds, the
read fails.

Not covered:

- `labels` and `has_attachments` are not shown at `read_metadata` in lists;
  a read through an approved request returns them.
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
5. Reads through an approved request, the external model block and the
   person's log (see above), with `GET …/defaults`, `GET …/grants` and
   `DELETE …/grants/{id}` for the settings page: Settings, Agents, in
   `apps/web/src/features/settings/components/agent-object-access-setting.tsx`.
6. The remaining entities, one at a time.
