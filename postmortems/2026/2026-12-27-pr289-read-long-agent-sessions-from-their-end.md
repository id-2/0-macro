---
pr: 289
title: "fix(extensions): read long agent sessions from their end"
date: 2026-12-27
area: "extensions"
crates:
  - "document_storage_service"
paths:
  - "services/document_storage_service/src/extensions_journal.rs"
  - "services/document_storage_service/src/extensions_broker_calls.rs"
  - "services/document_storage_service/src/extensions_dispatcher.rs"
severity: user-facing
source: written
---

# fix(extensions): read long agent sessions from their end

[#289](https://github.com/id-2/0-macro/pull/289).

## Symptom

In an agent session with more than 500 log rows, extensions saw only its beginning: an old plan, old messages, a trace summary and search that missed recent work. A side chat branched from such a session could miss its newest turns. A tool call that only reported progress was shown as completed.

## Root cause

The journal and the plan read the log with `ORDER BY created_at ASC LIMIT 500`, and a streamed answer alone can take hundreds of rows. The SDK documents `limit` and `afterEntryId` for `sessions.journal`, but the server ignored both, so a reader could not get further. The fork copied the first 2,000 rows and dropped the rest without an error. A `tool_call_update` without a status fell back to `completed`, although such an update leaves the status as it was.

## Fix

One module, `extensions_journal.rs`, reads the journal and the plan. It returns the newest entries by default, honours `limit` and `afterEntryId`, and counts turns from the start of the session. A page is empty only at the end of the log. The plan has its own query. A fork copies up to 10,000 rows in one statement and refuses a longer session.

## How it was found

Code review of merged pull requests.

## Prevention

Tests read a session longer than one page from its end, follow it past thousands of progress updates, copy it into a fork, and project a tool call update without a status.

## Prior art

- None found.
