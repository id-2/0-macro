# Deliver a verified archive to a mail account

Two explicit destinations are available. `transfer.py` delivers to a JMAP
account. `rox_import.py` delivers to the application's historical import API,
so imported messages can be read in its normal mail view. Choose one destination
for an occurrence; these commands do not reconcile two independently imported
copies. The application API must be deployed separately before the second path
can be used. Neither command provisions a mailbox or changes mail routing.

Use Python 3.12+ on Linux or macOS and a private working directory. The target
is an account the operator owns or is authorized to migrate. The command uses
the account's normal credentials. It never requests submission capabilities
or calls EmailSubmission. The local archive, plan and journal contain private
mail data and are not encrypted by these commands.

The local archive from `archive.py` is the input. [IMAP.md](IMAP.md) describes
reading another provider without altering its messages. File import also
supports EML, known mboxrd exports and decrypted Proton export pairs.

## Plan before writing

Put credentials in a regular JSON file owned by the operator, with mode 0600
and a maximum size of 64 KiB. Supply exactly `username` and `password`, or
exactly `bearer`. Symlinks and non-regular files are rejected. Never put secrets
in a command-line argument, plan, source tree or log. The operator obtains the
account ID from the target JMAP session. Accounts, API and blob endpoints are
confirmed on every run. Plans and mappings must also be private regular files
owned by the operator; their size limit is 34 MiB.

Run from the repository root, replacing the paths and endpoint with the
chosen test account. The plan command performs discovery and reads folders.
It does not create folders or messages.

```sh
python3 tooling/mail_archive/transfer.py plan ./archive.db ./plan.json \
  --session https://mail.example.invalid/.well-known/jmap \
  --account-id account-id --credentials ./auth.json \
  --mapping ./snapshot/.source.json
```

For an EML-only archive the mapping is optional. The message's Date header is
then used as receivedAt and the plan records that source. A missing or invalid
date requires an explicit `--fallback-date` in UTC. The Date header does not
prove when a server received the message. Supply source metadata to preserve
the actual received date.

A source mapping has version 1, `complete: true`, an empty `source_errors`
list and `entries` keyed by the archive occurrence keys. Each entry supplies
`mailboxes` as folder paths, `keywords` as JMAP flags and `receivedAt` as a
timezone-qualified date. If present, `sha256` and `size` must match the archive.
A Proton archive requires an explicit complete mapping for each message.
Its raw sidecar is preserved, but unrecognized label IDs are never guessed.

Review the plan's account, folder paths, message count, byte count and dates.
Applying a plan creates a unique parent folder containing the mapped tree. Multiple
source labels become memberships in multiple folders under that parent.
Special source roles are kept as folder names. The command does not move old
drafts into the target's active Drafts folder or assign sending identities.

Use the same plan and journal to continue an interrupted run. Keep the staged
archive unchanged while applying the plan. To change the selected messages or
metadata, generate a new plan and review its contents before writing.

```sh
python3 tooling/mail_archive/transfer.py apply ./archive.db ./plan.json \
  ./delivery.db --credentials ./auth.json
python3 tooling/mail_archive/transfer.py verify ./archive.db ./plan.json \
  ./delivery.db --credentials ./auth.json
```

The source account can be disconnected once the archive and source inventory
are complete. Verification reads the saved messages from the target server,
downloads their stored blobs and compares bytes, folders, dates and flags.
It works without the original provider. Keep an independent source inventory
to assess completeness. A verified local subset does not prove full mailbox
coverage.

## Repetition and interrupted responses

Each message gets a unique migration keyword. A local SQLite journal binds
the exact plan to the destination and records intent before Email/import.
Confirmed RFC 8620 section 3.6.2 no-change method errors (such as
`serverUnavailable`) are recorded as `rejected` so a later `apply` retries
cleanly. If a response is lost or ambiguous, the next run searches that marker
and checks the saved message before considering any further write. An
unresolved result remains `uncertain_delivery`. No blind retry is made after
an ambiguous import.

Replaying a verified result checks the original destination ID again. A deleted
message, changed folder or changed flag is reported. It does not recreate or
overwrite what the user changed. When the server reports an existing duplicate,
the command reads it and checks its content and metadata. It never modifies the
existing object to make it match. Message-ID alone does not establish equality.

The journal is locked for one writer. A crashed process automatically releases
the operating-system lock. Keep the `.lock` file with the journal. Removing it
while a process is running can invalidate mutual exclusion.

The server may add its computed `$hasattachment` or `$hasnoattachment`
flag. Those annotations are tolerated. Other unexpected keyword, date or
folder changes fail verification.
The command does not invoke the application's normal inbound mail pipeline.
Any additional processing performed by a separately configured target server
must be assessed for that deployment.

## Boundaries and outcomes

- TLS is required. The explicit `--allow-loopback-http` option permits only a
  numeric loopback address for an isolated test host. There is no insecure-TLS
  switch. Discovery redirects stay on the selected origin. An API or blob URL
  on another origin is rejected before credentials or mail are sent there.
- Import requests contain one message, allowing per-message outcomes and
  bounded memory. The archive's limit is 32 MiB per message. The target may
  impose a lower upload or account quota.
- Folder creation and imported messages persist across retries. Stopping a
  command leaves verified results and a durable journal. There is no automatic
  destructive rollback.
- JSON output reports opaque source references, bounded error codes, a trace
  ID and network phase durations. It never includes message content or secrets.
- Exit 0 means all planned messages were verified. Exit 2 means some remain
  unresolved. Exit 1 means discovery, planning or a whole-run invariant failed.
- The tool writes into a JMAP account. Linking that account to the application
  identity and projecting messages into the application UI are separate steps.

## Reproduce the real-server verification

Obtain and verify a Stalwart 1.3.0 binary separately. The verifier does not
download or install a server. Run from the repository root:

```sh
python3 tooling/mail_archive/verify_stalwart.py --binary ./stalwart
```

It creates a fresh temporary datastore, random credentials and an HTTP-only
listener on an ephemeral loopback port. It uses synthetic addresses under
`example.invalid`. No existing account, public listener or mail-delivery
configuration is used. The server may download its own web application during
startup; first startup has a bounded three-minute readiness deadline.

The checks include three source occurrences with one shared Message-ID, two
identical MIME files, a decoded attachment larger than 2 MiB, nested folders,
flags and dates. An import response is deliberately discarded only after the
real server has accepted the message. Resuming must find that occurrence and
leave exactly three destination messages. Verification downloads the actual
stored blobs. The server is then restarted to check durable recovery. A changed
flag must fail verification, and deleting a migrated message must not silently
recreate it. Temporary credentials, messages and the datastore are removed when
the verifier exits. A final `ok: true` requires all explicit checks to pass,
including when Python optimization is enabled.

This is a protocol verification against the pinned server version. It does not
establish application UI integration or compatibility with every JMAP provider.

## Validate plan completeness without a server

This example runs with
`PYTHONPATH=tooling/mail_archive python3 -B -m doctest tooling/mail_archive/TRANSFER.md`.
It ensures that removing one entry from a two-message plan cannot silently
turn a partial migration into a complete result.

```pycon
>>> from transfer import validate_plan, TransferError
>>> source = [{"key": "a"}, {"key": "b"}]
>>> try:
...     validate_plan({"entries": [{"key": "a"}]}, source)
... except TransferError as error:
...     print(error)
plan_inventory_mismatch
>>> try:
...     validate_plan({"entries": [{"key": "a"}, {"key": "a"}]}, source)
... except TransferError as error:
...     print(error)
plan_inventory_mismatch

```

Received dates retain nonzero fractional seconds, including precision beyond
Python's microsecond field. Equivalent zero fractions normalize to whole seconds,
following [RFC 8620 section 1.4](https://www.rfc-editor.org/rfc/rfc8620#section-1.4).
No rounding is used when comparing destination dates.

```pycon
>>> from transfer import utc
>>> utc("2001-01-01T03:00:00.999+03:00")
'2001-01-01T00:00:00.999Z'
>>> utc("2001-01-01T00:00:00.123456789Z")
'2001-01-01T00:00:00.123456789Z'
>>> utc("2001-01-01T00:00:00.0000Z")
'2001-01-01T00:00:00Z'
>>> utc("2001-01-01T00:00:00.1234567Z") != utc("2001-01-01T00:00:00.1234568Z")
True
>>> try:
...     utc("2001-01-01T00:00:00+00:99")
... except TransferError as error:
...     print(error)
invalid_date
>>> try:
...     utc("2001-01-01T00:00:00.١Z")
... except TransferError as error:
...     print(error)
invalid_date

```

The source-completeness field must be an explicitly empty list. A missing or
incorrectly typed value is rejected before folder reads or destination writes.
The CLI has already authenticated and read the JMAP session at this point.

```pycon
>>> import archive
>>> from pathlib import Path
>>> from tempfile import TemporaryDirectory
>>> from transfer import make_plan, write_private
>>> area = TemporaryDirectory()
>>> base = Path(area.name)
>>> source = base / "source"
>>> source.mkdir()
>>> _ = (source / "one.eml").write_bytes(b"Subject: Snapshot\r\n\r\nBody")
>>> archive.ingest(source, base / "archive.db", "example")["new"]
1
>>> reasons = []
>>> for n, value in enumerate([None, False, "", {}, 0, "missing"]):
...     mapping = {"version": 1, "complete": True, "entries": {}}
...     if n != 5:
...         mapping["source_errors"] = value
...     mapping_path = base / f"mapping-{n}.json"
...     write_private(mapping_path, mapping)
...     try:
...         make_plan(base / "archive.db", None, base / "plan.json", mapping_path)
...     except TransferError as error:
...         reasons.append(str(error))
>>> reasons == ["source_snapshot_incomplete"] * 6
True
>>> (base / "plan.json").exists()
False
>>> area.cleanup()

```

A server's nullable result map is handled as an absent result. Other malformed
containers fail with a bounded code; an ambiguous import stays uncertain.

```pycon
>>> from transfer import execute as jmap_execute, metadata, read_plan, response_entry
>>> response_entry({"created": None}, "created", "mail", "invalid_import_response") is None
True
>>> try:
...     response_entry({"created": []}, "created", "mail", "invalid_import_response")
... except TransferError as error:
...     print(error)
invalid_import_response
>>> metadata(b"Date: Fri, 31 Dec 9999 23:59:59 -0500\r\nSubject: Edge\r\n\r\nBody", None, "2024-01-02T00:00:00Z", "Archive")["date_source"]
'explicit_fallback'
>>> class FakeJmap:
...     session_url = "https://mail.example.invalid/.well-known/jmap"
...     account_id = "acct"
...     endpoints = {"apiUrl": "https://mail.example.invalid/jmap", "uploadUrl": "https://mail.example.invalid/upload/{accountId}", "downloadUrl": "https://mail.example.invalid/download/{accountId}/{blobId}/{name}"}
...     def __init__(self, first_error):
...         self.first_error = first_error
...         self.folders = []
...         self.blobs = {}
...         self.emails = {}
...         self.markers = {}
...     def mailboxes(self):
...         return list(self.folders)
...     def lookup(self, marker):
...         return self.markers.get(marker)
...     def upload(self, raw):
...         blob_id = f"blob-{len(self.blobs) + 1}"
...         self.blobs[blob_id] = raw
...         return blob_id
...     def get_email(self, email_id):
...         return dict(self.emails[email_id])
...     def download(self, blob_id):
...         return self.blobs[blob_id]
...     def call(self, name, args):
...         if name == "Mailbox/set":
...             spec = args["create"]["folder"]
...             folder_id = f"mb-{len(self.folders) + 1}"
...             self.folders.append({"id": folder_id, "name": spec["name"], "parentId": spec["parentId"], "myRights": {"mayAddItems": True}})
...             return {"created": {"folder": {"id": folder_id}}}
...         assert name == "Email/import"
...         if self.first_error is not None:
...             code, self.first_error = self.first_error, None
...             raise TransferError(code)
...         spec = args["emails"]["mail"]
...         email_id = f"em-{len(self.emails) + 1}"
...         self.emails[email_id] = {"id": email_id, "blobId": spec["blobId"], "size": len(self.blobs[spec["blobId"]]), "mailboxIds": dict(spec["mailboxIds"]), "keywords": dict(spec["keywords"]), "receivedAt": spec["receivedAt"]}
...         for keyword in spec["keywords"]:
...             if keyword.startswith("rox-import-"):
...                 self.markers[keyword] = email_id
...         return {"created": {"mail": {"id": email_id}}}
>>> retry_area = TemporaryDirectory()
>>> retry_root = Path(retry_area.name)
>>> retry_src = retry_root / "source"
>>> retry_src.mkdir()
>>> _ = (retry_src / "one.eml").write_bytes(b"Date: Tue, 01 Jan 2019 12:00:00 +0000\r\nSubject: Retry\r\n\r\nBody\r\n")
>>> archive.ingest(retry_src, retry_root / "archive.db", "retry")["new"]
1
>>> jmap_double = FakeJmap("method_serverUnavailable")
>>> make_plan(retry_root / "archive.db", jmap_double, retry_root / "plan.json")["planned"]
1
>>> jmap_plan = read_plan(retry_root / "plan.json")
>>> jmap_execute(retry_root / "archive.db", jmap_plan, jmap_double, retry_root / "retry.db")["counts"]
{'method_serverUnavailable': 1}
>>> jmap_execute(retry_root / "archive.db", jmap_plan, jmap_double, retry_root / "retry.db")["counts"]
{'verified_new': 1}
>>> partial_double = FakeJmap("method_serverPartialFail")
>>> make_plan(retry_root / "archive.db", partial_double, retry_root / "partial-plan.json")["planned"]
1
>>> partial_plan = read_plan(retry_root / "partial-plan.json")
>>> jmap_execute(retry_root / "archive.db", partial_plan, partial_double, retry_root / "partial.db")["counts"]
{'method_serverPartialFail': 1}
>>> jmap_execute(retry_root / "archive.db", partial_plan, partial_double, retry_root / "partial.db")["counts"]
{'uncertain_delivery': 1}
>>> retry_area.cleanup()

```

## Read the archive in the application

The historical import API accepts at most 1,000 occurrences, 2 GiB total and
32 MiB per message per job. Use separate, explicitly reviewed archive batches
for larger sources. A job preserves exact RFC 822 bytes and decoded attachments,
the received date to PostgreSQL microsecond precision, read/starred flags,
and source folder paths. Finer source date precision is refused before an API
write, while the original MIME header stays untouched. Source folders become
the target's folders: `Inbox` (any ASCII case), `Sent` and `Drafts` are the
mailbox's system folders, `Archive` is All Mail only, and every other path is a
label with the same name, so one message can carry several labels and nested
folders keep their tree. A path equal to another system label ID (`TRASH`,
`SPAM`, `UNREAD`, `STARRED`, `IMPORTANT`, `CATEGORY_*`) or longer than 255
characters is refused when a new plan is made; map it to another name in the
source step. An already saved plan stays resumable, and the service keeps such
a path as provenance only. Mail from Sent is marked sent. A source draft lands
in Drafts but never becomes sendable. Draft, sent, deleted and custom keywords are
not applied as flags. The plan lists those keywords in `unapplied_keywords`,
and keeps the source metadata.

Create and review an offline plan. No target discovery or authentication occurs
during this command. `--api` is the email service base URL; deployments that
mount the service behind a gateway may require a path prefix.

```sh
python3 tooling/mail_archive/rox_import.py plan ./archive.db ./rox-plan.json \
  --api https://mail-api.example.invalid \
  --mailbox 00000000-0000-4000-8000-000000000001 \
  --mapping ./snapshot/.source.json
```

The target must already be an owned first-party mail link. This command does
not create the link or provision a mail host. An EML-only archive may omit the
mapping; an absent Date then requires `--fallback-date`. An IMAP capture, mboxrd
archive or decrypted Proton export uses the same validated archive input as
the JMAP path above. Proton metadata must still be explicitly mapped.

Put a valid personal session JWT in a private regular file containing exactly
`{"bearer":"<personal-session-jwt>"}`. The API refuses account API keys, scoped
program tokens, managers and internal callers. Never put this value into the
command line, plan, repository or report. Renew an expired session in the
normal sign-in flow and replace only the private credential file.

```sh
python3 tooling/mail_archive/rox_import.py apply ./archive.db ./rox-plan.json \
  --credentials ./session.json
python3 tooling/mail_archive/rox_import.py verify ./archive.db ./rox-plan.json \
  --credentials ./session.json
```

The server owns the durable journal. Reuse the same plan after a crash or lost
reply; do not generate another UUID for a retry. `apply` starts a planned job,
continues a running one, and verifies committed occurrences. A paused job
requires the explicit `resume` command. `pause` and `cancel` use the same
archive, plan and credential arguments. Cancellation retains accepted mail;
it never performs a destructive rollback. A completed occurrence that the user
subsequently deleted is reported as `deleted_after_import`, never recreated.

### Catch up and roll back

A plan made from an IMAP snapshot's `.source.json` carries the snapshot's
source key and, per source folder, its UIDVALIDITY and the UID range it read.
Rox stores the range on the job. After switching, fetch the cursor (the highest
UID per folder that completed jobs of the source cover without a gap) and take
a catch-up snapshot of only newer mail
into a new output directory, with the same `--source` tag and account:

```sh
python3 tooling/mail_archive/rox_import.py cursor ./rox-plan.json \
  --credentials ./session.json --output ./cursor.json
python3 tooling/mail_archive/imap_source.py ... --since ./cursor.json --output ./catch-up
```

Then archive, plan and apply the catch-up as above. A folder whose UIDVALIDITY
changed is read in full. Rox never imports an occurrence twice for one source
and mailbox: an occurrence an earlier job imported is marked `duplicate` in the
new job, is not uploaded and is reported as `already_imported`, including when
the owner has since deleted that message; jobs planned before source keys
existed count too. Jobs with failed items, cancelled and rolled-back jobs leave
a gap that holds the cursor back until a catch-up rereads it. A Gmail
`--label` snapshot records no UID range and always rereads the labels.

`rollback` undoes one finished (completed or cancelled) job. `--preview`
counts what it would do without changing anything:

```sh
python3 tooling/mail_archive/rox_import.py rollback ./rox-plan.json \
  --credentials ./session.json --preview
python3 tooling/mail_archive/rox_import.py rollback ./rox-plan.json \
  --credentials ./session.json
```

It removes only messages this job created that are still as imported. A
message the owner moved, labelled, starred, replied to or filed (its thread)
into a project, or whose thread gained other mail, is kept and listed in
`kept`; occurrences another job created and messages already deleted are only
counted. Labels the import created stay. A repeat returns the same report and
removes nothing; a rolled-back occurrence can be imported again by a later job.

The client opts in to a compact `ImportItemReceipt` on uploads with
`PUT /email/imports/{job}/items/{key}?receipt=item`. On servers that support
compact receipts, this PUT and `GET /email/imports/{job}/items/{key}` return
`job_id`, `target_link_id`, `job_state`, one `item`, and `updated_at`. The client
checks the job, target, occurrence key and all frozen entry metadata before
merging that item. It does not use the timestamp to order receipts. A lost PUT
reply causes one item GET, without retransmitting the message. If that GET
still reports pending, a later invocation with the same plan can resume it.

The complete manifest is validated after create/get/control, not on every
occurrence. After uploads, the client refreshes the full job once and verifies
that authoritative report. A non-running state in any item receipt stops new
uploads immediately, including when another device completed the remaining
items. A final refresh never restarts uploads. With compact receipts, complete
reports at start, an optional control transition and the final boundary are
the only linear-sized reads.

An older server ignores `?receipt=item` and returns the full `ImportJob` on
PUT. The client still accepts that reply and falls back to
`GET /email/imports/{job}` if the keyed GET returns `404` or `405`. A PUT
without the opt-in still requests the full report. Saved plans keep their
existing IDs, digests and format; source IMAP/JMAP behavior is unchanged.

Verification downloads each original through the normal
`/email/messages/{id}/eml` endpoint and compares its byte count and SHA-256.
Exit 0 means every planned original was independently read back; exit 2 means
the report contains pending, failed, deleted or mismatching occurrences.
Original byte verification includes the encoded attachment bytes; it does not
replace a server-side test of decoded attachment delivery. No command runs a
mail-arrival, notification, calendar, CRM or agent operation. Search and live
cache projection of historical messages are separate integration work.

### Executable client regressions

These cases exercise the client against a small contract double, not a running
application service. The separate Stalwart fixture still checks real JMAP I/O.
Corrupted source rows are rejected before opening the archive or loading
credentials, with a bounded JSON error and no traceback from the CLI.

```pycon
>>> import copy, uuid
>>> import rox_import
>>> from tempfile import TemporaryDirectory
>>> from pathlib import Path
>>> folder = TemporaryDirectory()
>>> root = Path(folder.name)
>>> source = root / "source"
>>> source.mkdir()
>>> raw = b"From: sender@example.invalid\r\nTo: reader@example.invalid\r\nDate: Tue, 01 Jan 2019 12:00:00 +0000\r\nSubject: Archive\r\n\r\nOriginal bytes.\r\n"
>>> _ = (source / "one.eml").write_bytes(raw)
>>> _ = (source / "two.eml").write_bytes(raw)
>>> _ = archive.ingest(source, root / "archive.db", "fixture")
>>> result = rox_import.plan(root / "archive.db", root / "plan.json", "https://mail-api.example.invalid", "00000000-0000-4000-8000-000000000001")
>>> result["planned"], uuid.UUID(result["job"]).version
(2, 7)
>>> saved = rox_import.load_plan(root / "plan.json", root / "archive.db")
>>> len({entry["key"] for entry in saved["manifest"]["entries"]})
2
>>> len({entry["sha256"] for entry in saved["manifest"]["entries"]})
1
>>> invalid_fields = {"key": [], "sha256": None, "metadata_sha256": "bad", "catalogue_sha256": {}, "size": "12", "receivedAt": [], "keywords": [], "mailboxes": [None], "date_source": None, "source_metadata": {"source_flags": [False]}}
>>> for field, invalid in invalid_fields.items():
...     broken = copy.deepcopy(saved)
...     broken["source_rows"][0][field] = invalid
...     bad_plan = root / ("bad-" + field + ".json")
...     write_private(bad_plan, broken)
...     try:
...         rox_import.load_plan(bad_plan, root / "unopened-archive.db")
...     except TransferError as error:
...         print(field, error)
key invalid_plan
sha256 invalid_plan
metadata_sha256 invalid_plan
catalogue_sha256 invalid_plan
size invalid_plan
receivedAt invalid_plan
keywords invalid_plan
mailboxes invalid_plan
date_source invalid_plan
source_metadata invalid_plan
>>> import json, subprocess, sys
>>> rejected = subprocess.run([sys.executable, "-B", rox_import.__file__, "apply", str(root / "unopened-archive.db"), str(root / "bad-keywords.json"), "--credentials", str(root / "unopened-credentials.json")], capture_output=True, text=True, check=False)
>>> rejected.returncode, json.loads(rejected.stdout), rejected.stderr
(1, {'ok': False, 'error': 'invalid_plan'}, '')
>>> source = {"key": "a" * 64, "folders": [{"folder": "b" * 64, "uidvalidity": 7, "last_uid": 12}]}
>>> sourced = rox_import.manifest_from_rows(saved["source_rows"], saved["manifest"]["target_link_id"], saved["manifest"]["id"], saved["manifest"]["fallback_received_at"], source)
>>> sourced["source"] == source, {k: v for k, v in sourced.items() if k != "source"} == saved["manifest"]
(True, True)
>>> for bad in ({"key": "a/b", "folders": []}, {"key": "a", "folders": [{"folder": "b", "uidvalidity": 0, "last_uid": 1}]}, {"key": "a", "folders": [source["folders"][0]] * 2}):
...     try:
...         rox_import.source_cursor(bad)
...     except TransferError as error:
...         print(error)
invalid_source_cursor
invalid_source_cursor
invalid_source_cursor
>>> try:
...     rox_import.source_cursor({"key": "a", "folders": [{"folder": "b", "uidvalidity": 7, "after_uid": 13, "last_uid": 12}]})
... except TransferError as error:
...     print(error)
invalid_source_cursor
>>> moved = {"key": "a", "folders": [{"folder": "b", "uidvalidity": 7, "last_uid": 12}, {"folder": "b", "uidvalidity": 8, "last_uid": 3}]}
>>> rox_import.source_cursor(moved, cursor=True) == moved
True
>>> first_key = saved["manifest"]["entries"][0]["key"]
>>> rolled = rox_import.rollback_report({"job_id": saved["manifest"]["id"], "state": "rolled_back", "preview": False, "removed": 1, "duplicates": 0, "already_deleted": 0, "kept": [{"key": first_key, "message_id": "00000000-0000-4000-8000-000000000002"}]}, saved["manifest"])
>>> rolled["removed"], rolled["kept"] == [{"ref": first_key, "reason": "changed_since_import"}]
(1, True)
>>> try:
...     rox_import.rollback_report({**rolled, "job_id": saved["manifest"]["id"], "kept": [{"key": "unknown", "message_id": "00000000-0000-4000-8000-000000000002"}]}, saved["manifest"])
... except TransferError as error:
...     print(error)
invalid_receipt
>>> from urllib.parse import urlsplit
>>> class Target(rox_import.RoxClient):
...     item_get_error = None
...     def __init__(self, value):
...         self.base = value["api"]
...         self.manifest = value["manifest"]
...         self.state = {**copy.deepcopy(self.manifest), "state": "planned", "created_at": "2026-12-15T00:00:00Z", "updated_at": "2026-12-15T00:00:00Z", "entries": [{"entry": copy.deepcopy(entry), "state": "pending", "message_id": None, "thread_id": None, "deleted": False, "error": None} for entry in self.manifest["entries"]], "counts": {"total": len(self.manifest["entries"]), "pending": len(self.manifest["entries"]), "imported": 0, "failed": 0, "total_bytes": sum(entry["size"] for entry in self.manifest["entries"]), "imported_bytes": 0}}
...         self.rows = {item["entry"]["key"]: item for item in self.state["entries"]}
...         self.puts = 0
...         self.commits = 0
...         self.job_gets = 0
...         self.item_gets = 0
...         self.eml_gets = 0
...         self.lose_reply = True
...         self.bytes = raw
...     def job(self, manifest):
...         self.job_gets += 1
...         return copy.deepcopy(self.state)
...     def receipt(self, key):
...         return {"job_id": self.state["id"], "target_link_id": self.state["target_link_id"], "job_state": self.state["state"], "item": copy.deepcopy(self.rows[key]), "updated_at": self.state["updated_at"]}
...     def control(self, manifest, action):
...         self.state["state"] = {"start": "running", "pause": "paused", "resume": "running", "cancel": "cancelled"}[action]
...         return copy.deepcopy(self.state)
...     def request(self, method, url, body=None, **options):
...         parts = urlsplit(url)
...         assert parts[:2] == urlsplit(self.base)[:2] and not parts.fragment
...         expected_query = "receipt=item" if method == "PUT" else ""
...         assert parts.query == expected_query, f"{method} expected query {expected_query!r}, got {parts.query!r}"
...         if method == "POST":
...             assert parts.path == "/email/imports"
...             return copy.deepcopy(self.state)
...         if method == "GET" and parts.path.startswith("/email/messages/"):
...             self.eml_gets += 1
...             return self.bytes
...         prefix = f"/email/imports/{self.manifest['id']}/items/"
...         assert parts.path.startswith(prefix)
...         key = parts.path.removeprefix(prefix)
...         item = self.rows[key]
...         if method == "GET":
...             self.item_gets += 1
...             if self.item_get_error:
...                 raise TransferError(self.item_get_error)
...             return self.receipt(key)
...         assert method == "PUT"
...         self.puts += 1
...         if len(body) != item["entry"]["size"] or archive.digest(body) != item["entry"]["sha256"]:
...             raise TransferError("content_mismatch")
...         if item["state"] == "pending":
...             item.update(state="imported", message_id=str(uuid.uuid4()), thread_id=str(uuid.uuid4()))
...             self.commits += 1
...             self.state["counts"]["pending"] -= 1
...             self.state["counts"]["imported"] += 1
...             self.state["counts"]["imported_bytes"] += item["entry"]["size"]
...         if self.state["counts"]["pending"] == 0:
...             self.state["state"] = "completed"
...         if self.lose_reply:
...             self.lose_reply = False
...             raise TransferError("transport_failed")
...         return self.receipt(key)
>>> target = Target(saved)
>>> from unittest.mock import patch
>>> with patch.object(rox_import, "receipt", wraps=rox_import.receipt) as full_validation:
...     report = rox_import.execute(root / "archive.db", saved, target)
...     report["counts"], full_validation.call_count
({'verified': 2}, 3)
>>> target.puts, target.commits, target.item_gets, target.job_gets, target.eml_gets
(2, 2, 1, 1, 2)
>>> len({item["message_id"] for item in target.state["entries"]})
2
>>> rox_import.execute(root / "archive.db", saved, target)["counts"], target.puts
({'verified': 2}, 2)
>>> target.item_gets, target.job_gets
(1, 1)
>>> target.state["entries"][0]["deleted"] = True
>>> rox_import.execute(root / "archive.db", saved, target)["counts"], target.puts
({'deleted_after_import': 1, 'verified': 1}, 2)
>>> target.bytes = b"changed"
>>> rox_import.execute(root / "archive.db", saved, target, verify_only=True)["counts"]
{'deleted_after_import': 1, 'source_mismatch': 1}
>>> target = Target(saved)
>>> _ = target.control(saved["manifest"], "pause")
>>> try:
...     rox_import.execute(root / "archive.db", saved, target)
... except TransferError as error:
...     print(error)
import_paused_use_resume
>>> target.puts
0
>>> rox_import.execute(root / "archive.db", saved, target, resume=True)["ok"]
True
>>> malformed = copy.deepcopy(target.state)
>>> malformed["entries"][0]["entry"]["size"] += 1
>>> try:
...     rox_import.receipt(malformed, saved["manifest"])
... except TransferError as error:
...     print(error)
manifest_changed
>>> fractional = copy.deepcopy(saved["manifest"])
>>> fractional["entries"][0]["received_at"] = "2019-01-01T12:00:00.12Z"
>>> server = copy.deepcopy(target.state)
>>> server["entries"][0]["entry"]["received_at"] = "2019-01-01T12:00:00.120Z"
>>> len(rox_import.receipt(server, fractional))
2
>>> finer = copy.deepcopy(saved["source_rows"])
>>> finer[0]["receivedAt"] = "2019-01-01T12:00:00.1234567Z"
>>> try:
...     rox_import.manifest_from_rows(finer, saved["manifest"]["target_link_id"], saved["manifest"]["id"], saved["manifest"]["fallback_received_at"])
... except TransferError as error:
...     print(error)
unsupported_date_precision
>>> reserved = copy.deepcopy(saved["source_rows"])
>>> reserved[0]["mailboxes"] = ["TRASH"]
>>> frozen = rox_import.manifest_from_rows(reserved, saved["manifest"]["target_link_id"], saved["manifest"]["id"], saved["manifest"]["fallback_received_at"])
>>> try:
...     rox_import.check_new_folders(frozen)
... except TransferError as error:
...     print(error)
reserved_folder_name

```

A pending answer after an interrupted upload remains pending until the next
invocation. Neither the first attempt nor reconciliation blindly resends bytes.

```pycon
>>> class UnacceptedTarget(Target):
...     def request(self, method, url, body=None, **options):
...         if method == "PUT" and self.puts == 0:
...             self.puts += 1
...             raise TransferError("transport_failed")
...         return super().request(method, url, body, **options)
>>> target = UnacceptedTarget(saved)
>>> target.lose_reply = False
>>> rox_import.execute(root / "archive.db", saved, target)["counts"]
{'pending': 1, 'verified': 1}
>>> target.puts, target.item_gets, target.job_gets
(2, 1, 1)
>>> rox_import.execute(root / "archive.db", saved, target)["counts"]
{'verified': 2}
>>> target.puts, target.commits, target.item_gets, target.job_gets
(3, 2, 1, 2)

```

Receipt validation binds one occurrence to its frozen job and rejects changes
to size, hash, flags, dates or folders, even when another occurrence has exactly
the same MIME. Invalid envelopes and ID half-pairs fail with bounded codes.

```pycon
>>> first, second = saved["manifest"]["entries"]
>>> compact = target.receipt(first["key"])
>>> for field in ("job_id", "target_link_id"):
...     malformed = copy.deepcopy(compact)
...     malformed[field] = str(uuid.uuid4())
...     try:
...         rox_import.item_receipt(malformed, saved["manifest"], first)
...     except TransferError as error:
...         print(field, error)
job_id destination_changed
target_link_id destination_changed
>>> changes = {"key": second["key"], "sha256": "0" * 64, "size": first["size"] + 1, "filename": "changed.eml", "is_read": not first["is_read"], "is_starred": not first["is_starred"], "received_at": "2020-01-01T00:00:00Z", "folders": ["Changed"]}
>>> for field, changed in changes.items():
...     malformed = copy.deepcopy(compact)
...     malformed["item"]["entry"][field] = changed
...     try:
...         rox_import.item_receipt(malformed, saved["manifest"], first)
...     except TransferError as error:
...         print(field, error)
key manifest_changed
sha256 manifest_changed
size manifest_changed
filename manifest_changed
is_read manifest_changed
is_starred manifest_changed
received_at manifest_changed
folders manifest_changed
>>> malformed_cases = [None, [], target.state, {**compact, "updated_at": None}, {**compact, "job_state": "unknown"}, {**compact, "item": {**compact["item"], "thread_id": None}}, {**compact, "item": {**compact["item"], "deleted": "false"}}, {**compact, "item": {**compact["item"], "error": "unbounded diagnostics"}}]
>>> failures = []
>>> for malformed in malformed_cases:
...     try:
...         rox_import.item_receipt(malformed, saved["manifest"], first)
...     except TransferError as error:
...         failures.append(str(error))
>>> failures == ["invalid_receipt"] * len(malformed_cases)
True
>>> class WrongReceiptTarget(Target):
...     def receipt(self, key):
...         response = super().receipt(key)
...         response["item"]["entry"]["key"] = "f" * 64
...         return response
>>> target = WrongReceiptTarget(saved)
>>> target.lose_reply = False
>>> try:
...     rox_import.execute(root / "archive.db", saved, target)
... except TransferError as error:
...     print(error)
manifest_changed
>>> target.puts, target.item_gets, target.job_gets
(1, 0, 0)

```

A terminal receipt can announce another device's writes. The client stops
uploading and refreshes once, then verifies all items from that full snapshot.
Pause and cancellation likewise stop after the acknowledged occurrence.

```pycon
>>> class ConcurrentTarget(Target):
...     def request(self, method, url, body=None, **options):
...         response = super().request(method, url, body, **options)
...         if method == "PUT":
...             for item in self.state["entries"]:
...                 if item["state"] == "pending":
...                     item.update(state="imported", message_id=str(uuid.uuid4()), thread_id=str(uuid.uuid4()))
...             self.state["state"] = "completed"
...             self.state["counts"].update(pending=0, imported=len(self.rows), imported_bytes=self.state["counts"]["total_bytes"])
...             response["job_state"] = "completed"
...         return response
>>> target = ConcurrentTarget(saved)
>>> target.lose_reply = False
>>> rox_import.execute(root / "archive.db", saved, target)["counts"]
{'verified': 2}
>>> target.puts, target.job_gets, target.item_gets, target.eml_gets
(1, 1, 0, 2)
>>> class StoppedTarget(Target):
...     def request(self, method, url, body=None, **options):
...         response = super().request(method, url, body, **options)
...         if method == "PUT":
...             self.state["state"] = self.stop_state
...             response["job_state"] = self.stop_state
...         return response
>>> for stop_state in ("paused", "cancelled"):
...     target = StoppedTarget(saved)
...     target.lose_reply = False
...     target.stop_state = stop_state
...     report = rox_import.execute(root / "archive.db", saved, target)
...     print(report["state"], report["counts"], target.puts, target.job_gets)
paused {'pending': 1, 'verified': 1} 1 1
cancelled {'pending': 1, 'verified': 1} 1 1
>>> class FullJobTarget(Target):
...     def receipt(self, key):
...         return copy.deepcopy(self.state)
>>> for missing_item in ("http_404", "http_405"):
...     full_target = FullJobTarget(saved)
...     full_target.item_get_error = missing_item
...     report = rox_import.execute(root / "archive.db", saved, full_target)
...     print(missing_item, report["counts"], full_target.puts, full_target.item_gets, full_target.job_gets, full_target.eml_gets)
http_404 {'verified': 2} 2 1 2 2
http_405 {'verified': 2} 2 1 2 2
>>> class PendingErrorTarget(Target):
...     def request(self, method, url, body=None, **options):
...         if method == "PUT" and self.puts == 0:
...             self.puts += 1
...             raise TransferError(self.put_error)
...         return super().request(method, url, body, **options)
>>> for put_error in ("http_409", "http_503"):
...     pending_target = PendingErrorTarget(saved)
...     pending_target.lose_reply = False
...     pending_target.put_error = put_error
...     pending_report = rox_import.execute(root / "archive.db", saved, pending_target)
...     print(pending_report["counts"], pending_report["items"][0]["error"], pending_target.puts, pending_target.item_gets, pending_target.job_gets)
{'pending': 1, 'verified': 1} http_409 2 1 1
{'pending': 1, 'verified': 1} http_503 2 1 1
>>> for bad_api in ("https://mail-api.example.invalid?", "https://mail-api.example.invalid#"):
...     try:
...         rox_import.endpoint(bad_api)
...     except TransferError as error:
...         print(error)
invalid_url
invalid_url
>>> folder.cleanup()

```

### Reproduce client and response-serialization measurements

Run the real old/new CLI implementations against an in-memory transport that
actually serializes and decodes the corresponding HTTP response shapes:

```sh
python3 -B tooling/mail_archive/benchmark_receipts.py \
  --output /tmp/mail-receipts-benchmark.json
```

Defaults cover 10, 100 and 1,000 occurrences, successful replies, the first
PUT reply lost and every PUT reply lost. Entries have the same byte length;
the 1,000-entry manifest is close to the 2 MiB limit. The fixture preserves
distinct occurrence keys for identical synthetic MIME. It discards a selected
reply only after commit and JSON serialization, then exercises the ordinary
CLI recovery path. The command sends no network requests.

The baseline is the exact `rox_import.py` at
`a47dcfcc396cd59b4ef15f74410e9e9c1117af85`, checked by SHA-256. If the checkout
does not contain that Git object, export the file from a checkout that does
and pass it explicitly; the harness never substitutes a rewritten baseline:

```sh
git show a47dcfcc396cd59b4ef15f74410e9e9c1117af85:tooling/mail_archive/rox_import.py \
  > /tmp/mail-import-baseline.py
python3 -B tooling/mail_archive/benchmark_receipts.py \
  --baseline /tmp/mail-import-baseline.py \
  --output /tmp/mail-receipts-benchmark.json
```

JSON output contains actual serialized and delivered metadata byte counters,
operation counts, response-fixture report assemblies, real validator call
counts, wall/CPU samples and source hashes. Dropped replies count as serialized
but not delivered; downloaded original MIME is counted separately. Byte
reduction factors are explicitly derived from measured counters. Assertions
reject per-item full GET/full validation regressions and check that both
clients independently verify the same result. Use `--repeats 3` to repeat each
case, with alternating execution order; one default run is not a latency
distribution.

JSON byte totals are uncompressed; no HTTP compression is simulated. The
long folder paths are deterministic synthetic padding, not a measured real-mail
metadata distribution. "Delivered" means decoded by the in-memory client,
not observed network traffic.

These measurements include Python JSON processing, SQLite reads and source
hashing. They exclude fixture setup, network, Rust, PostgreSQL and object
storage. Fixture report assemblies must not be reported as database report
assemblies or as end-to-end service performance. PostgreSQL plans and actual
HTTP acceptance remain separate evidence.

### Production HTTP acceptance

The local client checks do not establish live `email_service`
HTTP-to-object-storage acceptance. See
`docs/design/historical-mail-item-receipts.md` for the companion server work.
