---
pr: 121
title: "fix(extensions): check access to every session and project an extension reads"
date: 2026-12-28
area: extensions
crates:
  - "document_storage_service"
  - "extensions"
paths:
  - "crates/extensions/extensions/src/compose/catalog_loader.rs"
  - "crates/extensions/extensions/src/domain/authority/capability.rs"
  - "crates/extensions/extensions/src/domain/authority/decide.rs"
  - "services/document_storage_service/src/extensions_broker_calls.rs"
  - "services/document_storage_service/src/extensions_dispatcher.rs"
  - "services/document_storage_service/src/extensions_host_calls.rs"
  - "services/document_storage_service/src/extensions_runtime.rs"
severity: user-facing
source: written
---

## Symptom

- An extension installed from the catalog was refused every session, task and
  document with `permission_denied`, although consent and install succeeded.
- An extension allowed to read one session or one project could search the text
  of all recent sessions of the person. When the newest session was outside the
  grant, the search was refused even for sessions inside it.
- The agent tools of four packages (session cost, traces, session inspector and
  activity board) read any session the person can open, whatever the grant said.
- A member of a team could read what an extension remembered about a project
  they have no access to, through the extension's storage.
- In a team install, a message sent by a second person was dropped when the
  extension used the same repeat key as the first person. The second person got
  the id of the first person's message. Starting a session with a shared key
  failed for the second person.

## Root cause

- A catalog release cannot know the team it will be installed in, so
  `default_scope_for_capability` asked for `Scope::Team` with a nil id, and the
  grant kept it. The broker compares it with the real team of the object. This
  did no harm until every host call began to ask the broker
  ([#264](https://github.com/id-2/0-macro/pull/264)).
- `sessions.search` asked the permission broker about the newest visible
  session only, then searched up to 50. `sessions.list` asked about every row.
- The tool gate checks that a package holds some live `sessions.read` grant, not
  what the grant covers, and the tool handlers checked only the person's access.
- `memory.write` keeps its rows in `extension_shared_data` under
  `memory/<project>/`. `memory.read` checks access to the project, but the
  package storage routes read the same table and checked only the profile.
- The repeat key of `messages.post` was unique per install, and a team install
  serves several people. `sessions.start` derived the session id the same way.

## Fix

- The nil id has a name, `Scope::INSTALLED_TEAM`, and the broker resolves it from
  the install. In a team profile it covers objects of that team and those that no
  team holds and the caller can open. In a personal profile, which has no team, it
  covers what the caller can already open. The caller's own rights are checked
  after the grant. Stored grants work again without a migration or new consent.
- `model.complete` names the session's team, so a team install can call it.
- `rox.work-cost` computes a report through its storage key only after the same
  decision as its tool. A failed journal read fails `sessions.search`; it used to
  look like the session had no match. Reports stored earlier stay readable.
- `authorized_sessions` makes one broker decision per session, and both
  `sessions.list`, `sessions.search` and the activity board use it. The other
  tools ask about the session they were given (`ToolAccess::require_session`).
- A revoked grant leaves its session out of a collection. It used to fail the
  whole call.
- The storage routes leave shared keys under `memory/` out of lists and reads.
  A person's own keys under that prefix are unaffected.
- The person is part of the stored repeat key and of the id of a started
  session. Keys used before this change no longer match, so a repeat that spans
  the deploy can post a message or start a session a second time.

## How it was found

By reading the merged changes that added these calls. Tests on a real Postgres
database cover the search, the per-session decision of the tools, project memory
and both repeat keys.

## Prevention

- A check that becomes stricter needs a test with data the product itself wrote:
  tests wrote grants by hand with a real id, so the nil id went unnoticed.
- Ask what a second route to the same table checks. [#33](https://github.com/rox-one/rox/pull/33)
  fixed the same kind of gap for extension settings.
- A grant can be narrower than a collection, so a method that reads a collection
  needs a decision for each object it returns.
