# Deliver a verified archive to a JMAP account

Use Python 3.12+ on Linux or macOS and a private working directory. The target
is an account the operator owns or is authorized to migrate. The command uses
the account's normal credentials. It never requests submission capabilities
or calls EmailSubmission. The local archive, plan and journal contain private
mail data and are not encrypted by these commands.

The local archive from `archive.py` is the input. [IMAP.md](IMAP.md) describes
reading another provider without altering its messages. File import also
supports EML, known mboxrd exports and decrypted Proton export pairs.

## Plan before writing

Put credentials in a JSON file with mode 0600. Supply exactly `username` and
`password`, or exactly `bearer`. Never put secrets in a command-line argument,
plan, source tree or log. The operator obtains the account ID from the target
JMAP session. Accounts, API and blob endpoints are confirmed on every run.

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
Each plan creates a unique parent folder containing the mapped tree. Multiple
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
the verifier exits. A final `ok: true` requires all assertions to pass; do not
run the verifier with Python's `-O` option.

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
