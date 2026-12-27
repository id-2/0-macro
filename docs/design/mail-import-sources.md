# Mail import sources: Gmail, Outlook and IMAP

Historical mail moves from another provider into a first-party Rox mailbox in
three steps: a read-only source snapshot, a frozen import manifest, and the
owner-only import API (`services/email_service/src/api/email/imports.rs`).

## Decisions

| Question | Choice | Reason |
| --- | --- | --- |
| Where the source is read | On the owner's machine by `tooling/mail_archive/imap_source.py`; the browser wizard prepares the command and uploads its result through the same import API | Reuses the shipped owner-only API; the service never holds provider passwords or tokens |
| External migration engines | Not linked or vendored; a copyleft engine may only be evaluated as a separately run tool on a test stand | In-process dependencies must be permissively licensed |
| Gmail access | IMAP with `X-GM-MSGID` and `X-GM-LABELS` | Extends the existing adapter; one code path, XOAUTH2 already supported |
| Outlook access | IMAP with a password or XOAUTH2 bearer | Same adapter; a Graph reader is a later option only for archives IMAP cannot reach |
| Provider sign-in | Configuration-gated; IMAP with an app password ships first | No verified provider app is required for the first version |

## Deduplication

The generic IMAP snapshot keeps one occurrence per source folder and UID.
Gmail exposes every message in each of its label folders, so `--provider
gmail` reads only the RFC 6154 `\All` folder, where a message appears once,
and turns its `X-GM-LABELS` into the entry's destination folders. One message
with labels A and B is one manifest entry with folders A and B. `X-GM-MSGID`
is recorded and must be unique inside a snapshot. Generic discovery also skips
virtual `\All` and `\Flagged` views unless the owner maps them explicitly.

## Folder reconstruction

Each manifest entry already carries a bounded `folders` list. Source adapters
use fixed names for system roles: `Inbox` (any ASCII case of `INBOX`), `Sent`,
`Drafts` and `Archive`. The import service creates missing destination labels
in the target mailbox and attaches the message to them in the same transaction
as the message itself. `Inbox`, `Sent` and `Drafts` map to the mailbox's system
labels; `Archive` means All Mail only. Every other path becomes a user label
with the same `/`-separated name, so nested source folders keep their tree.

Imported drafts get the Drafts label but never the sendable draft state or a
send time: no import path can deliver mail. Source flags other than read and
starred stay in the local plan as provenance.

## Secrets

Credentials are read from a private `0600` file and used only for the IMAP
login. They never appear in command arguments, snapshot state, manifests,
import requests or reports, and the import service never receives them.

## Catch-up

A finished import is not the end of a move: mail keeps arriving at the old
address. A catch-up is an ordinary import job whose manifest holds only what
the source gained since. The steps, all on the owner's machine:

1. `rox_import.py since` reads the owner's jobs for the destination and writes
   what they already hold: for each source, its folders' cursors and the keys
   of the messages it delivered.
2. `imap_source.py snapshot --since` lists each folder but downloads only
   messages whose key is not among them.
3. `rox_import.py plan` and `apply` continue as for the first import.

The position lives in Rox, in the job, not in a file on the machine that ran
the first import. The manifest's optional `source` carries:

| Field | Meaning |
| --- | --- |
| `key` | SHA-256 of the source host, port and account. The service never sees them |
| `kind` | `imap` or `gmail` |
| `cursors` | Per folder: SHA-256 of its name, `UIDVALIDITY` and the last UID read |
| `reset` | A folder's `UIDVALIDITY` changed, so its keys no longer match |

The `source` is stored beside the frozen manifest, so an instance of the service
that predates catch-up still reads every job. That instance does reject a new
manifest that has a `source`; the service must be released before the tool.
A partial snapshot has no `source`, so it can never move a cursor past mail
that was not read.

The server does not trust the cursor. When a job with a `source` is created,
started or uploaded to, an occurrence with the key and bytes of a message that
an earlier job delivered to the same inbox is recorded as `already_present`
and points at that message. The inbox lock makes this decision final, so two
jobs planning the same occurrence create one message. A message the owner
deleted stays deleted; one that a rollback removed can be imported again.

After a `UIDVALIDITY` change every UID in the folder is new. The snapshot plans
the whole folder again and the server also matches the remaining occurrences
of that source by bytes and folders, one to one: two equal messages stay two,
and a third is imported.

Known limits:

- A message the owner moved between source folders has a new IMAP UID and is
  imported again. Gmail's `X-GM-MSGID` does not change, so this does not
  happen there.
- A source with more than 1,000 folders imports, but without catch-up.
- An occurrence that failed permanently counts as read; correcting it needs its
  own import.

## Rollback

Rollback removes what one job created. It never touches the source mailbox.

| Question | Choice | Reason |
| --- | --- | --- |
| Which messages | Only rows where this job created the message; an `already_present` one belongs to another job | A dedup hit was there before the import |
| Changed messages | Kept and listed in the report | The owner's work outlives the import that brought the message |
| Messages a later catch-up refers to | Kept and listed. Rolling back the newest import first removes them all | The catch-up counts them as delivered and did not copy them again |
| What is a change | Moving, starring, filing, replying to, drafting on, forwarding, sharing, mentioning or setting a reminder on it. Reading it is not | Opening a message to check the import must not pin it |
| When | After the job completed or was cancelled | An unfinished job could create messages behind the rollback |
| Who | The owner's interactive session, like every import call | An agent or API key must not delete mail |

`GET /email/imports/{id}/rollback` counts what would be removed and lists what
stays; the confirmation shows those numbers. `POST` does it in transactions of
100 messages, each taking the inbox, job, thread and message locks in that
order and deciding after the locks are held, so a reply being written either is
seen or waits. The decision for each message is recorded with its
deletion, so a repeat after a lost reply continues and a repeat after the end
changes nothing. Threads go when their last message does. Original and
attachment objects go to the existing delayed cleanup queue through the source
row's trigger; that queue still checks for other references before it deletes.

A message changed between the preview and the confirmation is kept, so the
result can remove fewer messages than the preview counted, never more than the
job created. If the service stops between a commit and the event that
follows it, search can show a removed message until its next reindex, as with any
other deletion.
