# Evidence for an agent's result

An owner who opens an agent's result needs to see what it started from, what it
did, what checked it and who approved it, in one place, and to trust that nobody
edited that record afterwards. The parts exist separately: the session row, the
captured changes, the activity history and GitHub's checks. This design records
them together as they happen.

The code is `crates/ai/sessions/agent_evidence/{core,inbound,outbound}`.

## What a result is

A result is one captured changeset of a session: the diff between a base and a
head commit of the linked pull request. Code changes come first; documents and
mail are not covered. A new head is a new result, so a review of the previous
head does not carry over.

## The log

Each session has one append-only log, `agent_result_evidence_event`, and one
head row, `agent_result_evidence`. An event is one of:

| Kind | Holds | Recorded |
| --- | --- | --- |
| `setup` | agent, model, harness, compute size, task, SHA-256 of the instructions | when the first turn is under way, and when it changes |
| `changes` | repository, base and head commit, changed files with line counts, whether check rules changed | after each turn, once the changes are captured |
| `actions` | recorded workspace actions counted by verb, action and entity type, and the ids of the code invocations behind them | after each turn |
| `checks` | the repository, the head commit and its check runs: name, status, conclusion | after each turn, and when the card is opened or reviewed |
| `review` | the decision, who made it, which result it is about | when a person decides |

An event is appended only when it differs from the last one of its kind. The
card shows the latest of each. A recorder reads the end of the log before it
reads the fact, and its append fails if the log has moved since. It then reads
the fact again, so a slow recorder cannot put an older result after a newer one.
A review is appended the same way: it lands only right after the log it was
checked against, so it cannot land after a newer result.

## Nine groups

The card always answers for all nine groups. A group with nothing recorded is
listed under `missing` with a reason, never left out.

| Group | From |
| --- | --- |
| Source | `changes`: repository and base commit |
| Instructions | `setup`: task and instructions hash |
| Executor | `setup`: agent, model, harness, compute |
| Access | always missing for now: nothing records which grants a session used |
| Actions | `actions` |
| Changes | `changes`: head commit and files |
| Checks | `checks`, only for the repository and head commit shown |
| Review | the last `review` of the changeset shown |
| Integrity | the log itself |

`actions` counts what reached the activity history. A runtime's own shell and
edit calls are not in it; they stay in the session's history.

## Integrity

An event's hash is SHA-256 over the session id, its position, its kind, its
time, its exact stored payload and the previous event's hash. The head row keeps
the number of events and the last hash. Verification recomputes the whole chain,
so it finds an edited, reordered, inserted or removed event, including one
removed from the end. The log is read in pages, so its length does not decide
how much memory a card takes. The database also refuses to update an event.

Someone who can write to the database can rebuild the whole chain and the head
together, and this would not be noticed. Signing the head with a key the
database does not hold would close that. It needs a new secret in every
environment, so it is left out for now.

## When an agent changes its own rules

A result that changes what it is judged by cannot pass on its checks alone.
`rules.rs` lists those files: agent instructions (`AGENTS.md`, `CLAUDE.md`,
`.agents/`, `.claude/` and the like), CI workflows and actions, commit hooks,
code owners, the usual check runners' files (`justfile`, `sgconfig.yml`, linter
settings, `vitest.config.*` and other test runners' configurations), and
top-level `checks/` and `rules/`. The comparison is the diff
itself: a file that differs between base and head is one whose hash at the start
differs from its hash at the check. When the file list was cut to fit, the
answer is "unknown" and is treated the same way.

Tests are not on the list, nor are manifests such as `package.json` and
`Cargo.toml`, which can also hold check commands. Agents are expected to change
them, and flagging each one would make the flag meaningless. The file list shows
them.

The verdict is derived on every read, first match wins:

1. `tampered`: the log does not verify. A review of such a result is refused.
2. `no_result`: nothing was captured.
3. `outdated`: the latest capture did not end with this result. It failed, is
   still running, or its result is not logged yet, so a newer one may exist that
   nobody has judged. A review is refused until a capture succeeds.
4. `changes_requested` or `approved`: a person decided on this result.
5. `review_required`: check rules changed, or it is unknown whether they did.
6. `checks_failed`, `checks_pending`, or `unverified` when there are no checks.
7. `checks_passed`: every check finished, at least one succeeded, none failed.

Only `checks_passed` sets `autoApprovable`. Anything that approves results
without a person must read that field. Nothing in the product does so today.

A review must come from a person's own signed-in session with edit access. A
token held by a program or an agent is refused. The session's owner may review:
the reviewer is independent of the agent, not of the owner.

## What is never recorded

Every payload is a struct in `facts.rs` with named fields; there is no free-text
field and no pass-through of source JSON. Prompts, replies, reasoning, tool
arguments and results, message and email text, instructions, check output, patch
text and tokens have no field to go in. Instructions are kept as a hash. A new
field needs a review against this list.

## Retention

The log is deleted with its session.
