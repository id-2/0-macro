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

## Catch-up and rollback

The delta cursor lives on the Rox import job, because the source is pulled by
the client. A snapshot's `.source.json` names an opaque source key (from the
`--source` tag and account) and, per read folder, its UIDVALIDITY and highest
UID; the plan freezes them in the manifest's `source`. Gmail uses the same
position in All Mail, and its occurrences stay keyed by `X-GM-MSGID`.

- `GET /email/imports/sources/{key}?target_link_id=` returns the highest UID
  per folder and UIDVALIDITY over the owner's completed jobs of that source.
  `imap_source.py --since` then reads only newer UIDs; a folder whose
  UIDVALIDITY changed is read in full.
- On create, and again under the mailbox lock before staging and commit, an
  occurrence key an earlier job of the same source and mailbox imported
  becomes a `duplicate` item that points at that message. It is not uploaded
  and never revives a message the owner deleted.
- `POST /email/imports/{id}/rollback` (preview with `GET`) acts on a completed
  or cancelled job under the link and job locks. It deletes only messages the
  job created whose labels (read state aside), star, thread and replies are
  unchanged, records an outcome per item and moves the job to `rolled_back`.
  Changed messages are kept and listed; duplicates and already deleted mail are
  counted. A repeat is a no-op. Removed occurrences can be imported again.
