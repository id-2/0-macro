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
If a response is lost, the next run searches that marker and checks the saved
message before considering any further write. An unresolved result remains
`uncertain_delivery`. No blind retry is made after an ambiguous import.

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
>>> from transfer import response_entry
>>> response_entry({"created": None}, "created", "mail", "invalid_import_response") is None
True
>>> try:
...     response_entry({"created": []}, "created", "mail", "invalid_import_response")
... except TransferError as error:
...     print(error)
invalid_import_response

```

## Read the archive in the application

The historical import API accepts at most 1,000 occurrences, 2 GiB total and
32 MiB per message per job. Use separate, explicitly reviewed archive batches
for larger sources. A job preserves exact RFC 822 bytes and decoded attachments,
the received date to PostgreSQL microsecond precision, read/starred flags,
and source folder paths as provenance. Finer source date precision is refused
before an API write, while the original MIME header stays untouched.
It creates read-only history in All Mail. Source folders do not become a new
folder tree; draft, sent, deleted and custom keywords are not applied. The plan
lists those keywords in `unapplied_keywords`, and keeps the source metadata.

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
>>> class Target:
...     def __init__(self, value):
...         self.base = value["api"]
...         self.manifest = value["manifest"]
...         self.state = {**copy.deepcopy(self.manifest), "state": "planned", "entries": [{"entry": copy.deepcopy(entry), "state": "pending", "deleted": False} for entry in self.manifest["entries"]]}
...         self.puts = 0
...         self.lose_reply = True
...         self.bytes = raw
...     def job(self, manifest):
...         return copy.deepcopy(self.state)
...     def control(self, manifest, action):
...         self.state["state"] = {"start": "running", "pause": "paused", "resume": "running", "cancel": "cancelled"}[action]
...         return self.job(manifest)
...     def request(self, method, url, body=None, **options):
...         if method == "POST":
...             return self.job(self.manifest)
...         if method == "GET":
...             return self.bytes
...         item = next(item for item in self.state["entries"] if url.endswith("/" + item["entry"]["key"]))
...         self.puts += 1
...         item.update(state="imported", message_id=str(uuid.uuid4()), thread_id=str(uuid.uuid4()))
...         if all(item["state"] == "imported" for item in self.state["entries"]):
...             self.state["state"] = "completed"
...         if self.lose_reply:
...             self.lose_reply = False
...             raise TransferError("transport_failed")
...         return self.job(self.manifest)
>>> target = Target(saved)
>>> rox_import.execute(root / "archive.db", saved, target)["counts"]
{'verified': 2}
>>> target.puts
2
>>> rox_import.execute(root / "archive.db", saved, target)["counts"], target.puts
({'verified': 2}, 2)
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
>>> folder.cleanup()

```
