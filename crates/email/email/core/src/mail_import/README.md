# Historical mail import

`MailImportService` captures historical RFC 5322 mail into the existing email
read model. Its only capabilities are the import repository, MIME parser and
object storage. It has no provider commands, invitation extraction, CRM,
notification, agent, document auto-import or search-index effect ports.

## Contract and limits

An authenticated inbox owner creates an immutable manifest with a client UUIDv7,
a directly owned `ROX` link, and unique occurrence keys. A repeat with the same
job ID and manifest returns the existing job; changed content or metadata
conflicts. The manifest accepts 1–1000 occurrences, at most 32 MiB per message,
2 GiB in total and 2 MiB of JSON. Larger archives use separate bounded jobs.
MIME parsing bounds headers to 256 KiB, possible delimiter lines to 1024,
traversal to 1024 parts/32 levels, decoded attachments to 64 MiB and recipients
to 1000. The delimiter preflight is conservative: a text body with more than
1024 lines starting `--` is rejected too. Header bounds use the first blank line,
including archives whose headers and body use different line endings. The
part-count and decoded-attachment budgets apply only to archive uploads; IMAP
sync keeps its existing depth limit and parsing behavior.

Folders are validated destination paths, reconstructed in the commit
transaction ([design](../../../../../../docs/design/mail-import-sources.md)).
`Inbox` (any ASCII case), `Sent` and `Drafts` attach the mailbox's system
labels; `Archive` means All Mail only. Every other path becomes a user label
with the same `/`-separated name, created when missing and reused when present,
so one message can carry several labels and nested folders keep their tree. A
path equal to another system label ID (`TRASH`, `SPAM`, `UNREAD`, `STARRED`,
`IMPORTANT`, `CATEGORY_*`) or longer than the 255-character label name remains
provenance only; manifests are not rejected for it, so earlier jobs stay
resumable, and the CLI refuses such paths when planning a new job. Mail from
Sent is marked sent. A source draft gets the Drafts label without the sendable
draft state. This stage does not rename existing
folders, preserve a provider's conversation grouping, or provision a mail host.
Existing first-party sending, incoming delivery and local message actions
remain available through their normal paths.

The manifest's received date wins. Manifest dates reject sub-microsecond
precision because PostgreSQL stores microseconds; the original MIME is unchanged.
Otherwise a valid MIME `Date` header supplies
the historical sort date. A missing/invalid date uses the frozen manifest
fallback, so a retry does not move mail to a new timestamp. Read/starred flags
are retained. Other provider keywords are not applied by this API; the CLI
retains them in its local plan. The source MIME and supplied folder paths remain
available as provenance. Imported messages are never actionable drafts or
outgoing work. Each source occurrence gets an independent thread.

`planned → running` requires explicit start. Running imports can pause, resume
or cancel. Imported occurrences remain imported after message deletion, with a
`deleted` receipt marker; repeats do not resurrect mail or reset user changes.
Malformed MIME is a terminal `failed` occurrence. Wrong upload size/digest,
transport/storage errors and contention leave the occurrence `pending` with a
bounded retry code. A job becomes `completed` when no pending entries remain;
its report may contain both imported and failed occurrences. A corrected
permanent failure needs a new manifest. Cancelling stops further commits and
retains mail already imported.

A manifest may name its `source`: an opaque account key and, per source folder,
UIDVALIDITY and the highest UID read. Completed jobs' highest positions per
folder and UIDVALIDITY form the catch-up cursor. Within one source and mailbox
an occurrence key imports once: when a job is created, and again under the link
lock before staging and commit, an occurrence an earlier job created becomes an
imported `duplicate` item pointing at that message, so it is never uploaded or
revived after deletion. A job whose every occurrence is a duplicate completes
when started.

Rollback (`rollback_state`, `rollback_outcome`) applies to a completed or
cancelled job and holds the link and job locks, then the message rows. It
removes a message the job created only when its labels (read state aside),
star, thread and replies are as imported; otherwise the message is kept and
reported. Duplicates and already deleted messages are counted, never touched.
Outcomes are stored per item and the job becomes terminal `rolled_back`, so a
repeat only re-reads the report. Deleting a message queues its imported objects
for deferred cleanup through the existing source-blob trigger; labels and
contacts the import created stay. A removed occurrence may be imported again.

SHA-256 checks, MIME decoding and attachment hashing run on a blocking worker,
outside the async request executor. Each service instance admits at most two
uploads through parsing, object storage and commit; excess requests receive a
retryable `busy` response. The worker owns its permit and bytes, so cancelling
the HTTP request does not admit more work while that parser is still running.
Terminal retries also verify their supplied bytes on the bounded worker.

## Authorization and ownership

The email domain owns import policy (`authorize_target`) and state transitions. `EmailPgRepo`
rechecks direct owner, `ROX` provider and non-removing inbox state under the
link/job locks before mutations. Delegated/shared read access cannot import.
Malformed JSON, invalid path parameters and body-limit rejections use the same
bounded JSON error envelope as domain failures; provider errors and request
contents are not reflected in these responses.
The immutable occurrence ledger is checked before calling the existing message
upsert, which would otherwise overwrite flags and body on conflict.

The adapter reuses email-owned contacts, message, thread and attachment writers.
Address facts stay in `email_contacts`; no CRM population is called. The exact
original has its own `email_message_source_blobs` reference. Attachments use
`email_attachment_blobs`, so normal authorized source/attachment endpoints can
read and verify them. Normal All Mail reads use the existing email rows.

## Transaction and object lifetime

Each request gets a fresh UUIDv7 attempt namespace. Object keys contain the job,
occurrence, attempt and SHA-256, without a source filename or mailbox address.
Before uploading, the repository reserves those keys in the existing cleanup
queue with a one-hour delay. All uploads share a 120-second budget. Commit
requires every reservation to exist, remain in the future and have no cleanup
lease; a missing or previously leased reservation is unsafe. A delayed cleaner
for an earlier attempt cannot touch a new attempt's keys.

The commit locks the inbox before the job, repeats owner/state and reservation
checks, then atomically writes email address facts, the message/thread, source
and attachment references, and receipt. The inbox uses `FOR NO KEY UPDATE`:
lifecycle writes remain excluded while concurrent contact inserts can acquire
their foreign-key `KEY SHARE` locks. Contact changes roll back with the message,
and rejected commits do not create contacts or fill their names. Successful
commits remove staging reservations so worker polls do not scan
live archives. The source row retains the bounded attachment-key list because
FK cascades may delete attachment rows first. A trigger on this new source table
re-enqueues the original and attachment keys when the message is deleted;
current reference rows still guard any shared objects. Failed or cancelled
attempts keep their delayed reservations and become collectible. MIME bytes are excluded from S3 tracing spans.

SQL reads are scoped by owner/job/occurrence, bounded by 20 jobs per page and
1000 items per job, with a 15-second statement timeout and a 5-second lock
wait. History continues with an opaque `(created_at, id)` cursor, so old
unfinished imports remain discoverable. The repository scans at most 21 owner
rows before checking current inbox eligibility; the extra row only determines
whether another page exists and never loads occurrence receipts. A page may
contain no visible jobs and still have a continuation cursor. The cursor is a
position, not authorization; every page repeats the owner and inbox checks.
Get/list responses read the job and its occurrence receipts in one
read-only repeatable-read snapshot, so concurrent completion or deletion cannot
mix states from different points in time. The additive migration uses a 1-second DDL lock timeout; it neither
rewrites historical email tables nor changes existing rows.

A forward check requires receipt message/thread IDs to be present together or
absent together, including pending and failed occurrences. It is added without
scanning existing rows and validated in a separate migration, preserving normal
reads and writes during the validation scan. The complete pair remains after
message deletion; no receipt foreign key can erase those tombstones.

An upload with `?receipt=item` returns one `ImportItemReceipt` (job ID,
target, job state, the item and `updated_at`) and never assembles the job
report; `GET /email/imports/{id}/items/{key}` returns the same shape for one
occurrence after a lost reply. Without the opt-in, an upload still returns the
complete job for older clients. See
[item receipts](../../../../../../docs/design/historical-mail-item-receipts.md).

## Validation boundaries

Repository regressions extend `email_pg_repo/test/all_mail.rs`: owner fences,
manifest retries, ordinary All Mail visibility, atomic blob references, local
flag preservation, deletion tombstones, pause/cancel/completion, cleanup races,
live-original cleanup protection, removal fences, contact rollback, concurrent
contact foreign-key inserts, consistent get/list snapshots, and permanent versus retryable failure accounting. MIME tests
extend the existing IMAP MIME test file because both adapters share the same
neutral parser. They cover the exact 1024/1025 boundary-line threshold, mixed
header/body line endings, date fallbacks and unchanged IMAP part handling.
Core tests cover bounded manifests, terminal transitions and bounded blocking
parsing whose permit survives request cancellation. API tests cover the personal
session guard and bounded JSON rejection responses.

A complete production rollout additionally requires the service's ordinary
build/database gates and infrastructure configuration. This module adds no
mail-host credentials, no provider OAuth wizard and no deployment action.
