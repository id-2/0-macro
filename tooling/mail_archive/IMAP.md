# Read-only IMAP source snapshot

`imap_source.py` copies selected source folders to a private local
EML corpus. Feed that corpus to `archive.py`, then use its `.source.json` mapping
with the JMAP transfer commands in [TRANSFER.md](TRANSFER.md). Python 3.12+ on
Linux or macOS is required; the adapter uses only the standard library.

The source connection uses verified implicit TLS, `EXAMINE`, UID operations and
`BODY.PEEK[]` partial fetches. It never uses `SELECT` in writable mode, `STORE`,
`COPY`, `MOVE`, `APPEND`, `EXPUNGE` or `CLOSE`. Reading an unread message does not
mark it read. This is a one-way snapshot, not mailbox synchronization.

## Run a snapshot

Use a private directory on encrypted local storage, outside version control.
Create the credentials JSON with a password manager or editor, restrict it to
mode `0600`, and give the command only its path. Supported credential objects are
`{"username":"source@example.invalid","password":"<app password>"}` and
`{"username":"source@example.invalid","bearer":"<OAuth access token>"}`.
OAuth uses XOAUTH2; obtaining or refreshing the token is outside this command.
Provider OAuth app registration, Gmail consent and a migration setup wizard are
not part of this CLI stage.
Account secrets never appear in command arguments, state files or reports.
LOGIN usernames are quoted as IMAP strings, including embedded spaces, quotes
and backslashes. This quoting is separate from imaplib's password quoting.

```sh
python3 tooling/mail_archive/imap_source.py \
  --host imap.example.invalid --port 993 \
  --credentials /private/source-credentials.json \
  --source source-snapshot-1 --folder INBOX --folder 'Archive/2024' \
  --output /private/source-snapshot

python3 tooling/mail_archive/archive.py ingest \
  eml source-snapshot-1 /private/source-snapshot/eml /private/source-stage.db
```

Pass exactly the same source tag to both commands. Replace the `--folder`
arguments with `--all-folders` to discover and snapshot every selectable folder
returned by `LIST "" "*"`. The adapter excludes `\Noselect` containers and records
the full discovery inventory, flags and hierarchy delimiters in the manifest.
It does not change subscriptions and does not infer that an IMAP account exposes
mail withheld by its provider. `--folder` remains useful for a limited trial.
Source names use IMAP modified UTF-7 on the wire; supply Unicode names normally
on the command line. `INBOX` is normalized across ASCII case variants.

For explicit selection, destination paths default to the selected source names.
With `--all-folders`, the server's hierarchy delimiter is converted to `/`;
for example, `Projects.2024` with delimiter `.` becomes `Projects/2024`.
A literal slash within a component or another ambiguous path requires an
explicit mapping. Quoted, atom and literal mailbox names are supported; unknown
LIST syntax fails rather than silently omitting folders. Optional
`--folder-map /private/folders.json` accepts a private JSON object such as
`{"INBOX":["Inbox"],"Archive/2024":["Imported/2024"]}`. Mapping a source to
several names deliberately creates multiple destination memberships. Override
names are literal destination paths. With explicit `--folder`
selection, provider-specific hierarchy separators are not inferred.
Destination paths use the same rules as the transfer plan: no empty, `.` or `..`
segments, ASCII control characters below U+0020, or components longer than 200 UTF-8 bytes. Invalid
paths are rejected before capturing any source messages or creating a snapshot.
The mapping may mention only selected folders and cannot change during retry.
Discovery is repeated on retry; a changed selectable-folder set or hierarchy
requires a new snapshot rather than silently enlarging the saved source scope.

For other source flags, pass `--keyword-map /private/keywords.json`, also mode
`0600`. For example, `{"custom-keyword":"project-alpha","\\Junk":"$junk"}`
maps an explicit custom flag and a provider's junk flag. Map values use the
JMAP keyword grammar and are normalized to lowercase; invalid mappings fail
before connecting or downloading. The standard four flags retain their meaning,
and `$recent` or `$deleted` cannot be target keywords. `$junk` and `$notjunk`
are standard JMAP meanings; a source provider's spelling still needs an explicit
map. See [RFC 8621, section 4.1.1](https://www.rfc-editor.org/rfc/rfc8621#section-4.1.1).

TLS certificate verification is always enabled for remote hosts. `--ca-file`
can supply a trusted CA file for a private server. There is no insecure TLS
fallback. `--plain-loopback` is solely for a disposable local test server and
accepts numeric loopback addresses such as `127.0.0.1`; it rejects remote hosts
and hostnames, including `localhost`. Implicit TLS remains the normal mode.

## What is preserved, and what blocks completion

| Source value | Snapshot and transfer representation |
| --- | --- |
| Complete MIME bytes, including attachments | Unchanged EML, byte count and SHA-256 |
| Selected source folder | Explicit destination mailbox names |
| `INTERNALDATE` | UTC `receivedAt`; MIME `Date` stays untouched |
| `\Seen`, `\Answered`, `\Flagged`, `\Draft` | `$seen`, `$answered`, `$flagged`, `$draft` |
| `\Recent` | Retained in `source_flags`; transient session state is not imported |
| `\Deleted` | Explicit `--keyword-map` to a custom provenance keyword (never `$deleted` or deleted state), or `unmapped_source_flags`; original flag retained |
| Any other flag or custom keyword | Explicit `--keyword-map` or `unmapped_source_flags`; original flag retained |
| Host, account, mailbox, UIDVALIDITY and UID | Stable opaque occurrence identity |

The root mapping is a version 1 object containing `source_kind: "imap"`,
`source_tag`, `complete`, `source_errors`, `warnings` and `entries`. Entry keys
are `archive.key(source_tag, "eml", relative_filename)`. Each entry carries
`mailboxes`, `keywords`, `receivedAt`, `sha256`, `size`, `source_flags` and an
opaque `source_ref`. Top-level `keyword_map` records the explicit mapping.
`.source.json` lives outside `eml/`, so `archive.py` sees
only MIME files. Unknown flags are not silently discarded to make a job green.

The adapter preserves individual folder occurrences. The same MIME bytes in
two source folders produce two occurrence identities, even with an identical
Message-ID. This first adapter does not merge Gmail label views into one message
or fetch proprietary `X-GM-LABELS` metadata. Select the desired folder scope
explicitly and review the plan before importing overlapping views.

## Retry, bounds and completion

The first successful `EXAMINE` and UID search freeze the UID list for each
folder. Each captured occurrence commits independently to a private SQLite
progress file. A retry checks the previous byte count and hash before reusing
that EML. It does not reread a successfully captured message or update its flags.
Adding an explicit keyword map on retry resolves previously unmapped flags from
the saved `source_flags`, without downloading the bodies again. Changing this
map changes the destination interpretation and requires a new transfer plan;
it never changes the preserved source flags or a previously created plan.
Interrupted, incomplete bodies never appear in the EML corpus. An interruption
after a complete EML but before its progress commit is recovered by comparing
that file with a fresh read. Source messages are never removed.

UIDVALIDITY changes, a missing uncaptured UID, invalid MIME, a damaged spool,
an unsupported flag or a read error make `complete` false. The command reports
fixed reason codes and opaque references, without server exception messages,
subjects, addresses or body fragments. Keep the private spool and retry the same
command after fixing the cause. Increasing a quota is safe. A source identity,
selected-folder or mapping change requires a new output directory. Concurrent
writers to one spool are rejected.

New messages arriving after a folder's frozen UID search are counted as
`arrivals_outside_snapshot` warnings. They are outside this snapshot, not silently
considered imported. To capture new arrivals, start a new snapshot and review
its occurrence/deduplication policy in the transfer plan. This version does not
provide a continuously updated cursor or automatic catch-up; per-folder
snapshots also are not an atomic account-wide point in time.

The default limits are 100,000 selected occurrences and 2 GiB of retained EML.
`--max-messages` and `--max-bytes` can raise those limits. A single message is
limited to the archive's 32 MiB. Lowering `--max-messages` below the saved UID
count on retry returns `message_limit_exceeded`, marks the existing manifest
incomplete and performs no source reads. Restore a sufficient limit to resume.
Partial body requests are at most 1 MiB plus
one final size-check byte, and oversized server literals are rejected before
allocation. A temporary EML can add up to 32 MiB of disk usage. MIME validation
loads one complete message into memory and adds parser/decoder overhead.
SQLite metadata, reports and filesystem overhead are additional to the retained
EML quota. Process-killed temporary files are cleaned on retry.

The target transfer reader currently limits a mapping file to 34 MiB, below the
source state reader's 128 MiB. Large accounts may need explicit folder-sized
batches with separate source tags, spools and plans before reaching the source's
message-count limit. This first stage does not claim unlimited account scale.
Empty folders remain in the discovery inventory; the target plan creates the
folders needed by imported occurrences, rather than recreating every empty one.

Exit `0` means every occurrence in the frozen scope was captured and its mapping
was represented. Exit `2` means a partial snapshot. Exit `1` means the operation
failed before a normal report. `.source.json` is marked incomplete while work
is running and becomes complete only after all selected folders finish. The
manifest proves local accounting, not authenticity of the remote server or
delivery into a target mailbox. Verify the subsequent JMAP transfer receipt.

## Executable acceptance example

Run `python3 -B -m doctest tooling/mail_archive/IMAP.md` from the repository root.
This deterministic connection fixture uses only synthetic MIME. It exercises
read-only calls, UID identity, date/flag mapping, interruption-safe repeat,
quota recovery, UIDVALIDITY rejection and integrity failure. Live transport
acceptance additionally needs the disposable host in `TRANSFER.md`.

```pycon
>>> import imaplib, json, re
>>> from pathlib import Path
>>> from tempfile import TemporaryDirectory
>>> from unittest.mock import patch
>>> from tooling.mail_archive.imap_source import capture, connect, decode_mailbox, fetch_metadata, mailbox_argument, internal_date, SourceError, credentials, discover_folders, list_token, validate_destination_path
>>> from tooling.mail_archive.archive import ingest, key
>>> class LoginFixture(imaplib.IMAP4):
...     def __init__(self, *args, **kwargs):
...         self.state = 'NONAUTH'
...     def _simple_command(self, command, *args):
...         assert command == 'LOGIN'
...         self.login_arguments = args
...         return 'OK', [b'synthetic login']
>>> login_name = 'synthetic "identity" \\ path'
>>> with patch('tooling.mail_archive.imap_source.BoundedIMAP', LoginFixture):
...     login = connect('127.0.0.1', 143, {'username': login_name, 'password': 'synthetic password'}, plain_loopback=True)
>>> parsed_name, remainder, quoted = list_token(login.login_arguments[0].encode())
>>> (parsed_name.decode(), remainder, quoted) == (login_name, b'', True)
True
>>> class Source:
...     validity = 17
...     flags = b'\\Seen \\Flagged'
...     body_calls = 0
...     select_calls = 0
...     messages = {11: b'Message-ID: <same>\r\nSubject: First\r\n\r\nfirst', 12: b'Message-ID: <same>\r\nSubject: Second\r\n\r\nsecond'}
...     def select(self, mailbox, readonly=False):
...         assert readonly and mailbox == '"INBOX"'
...         self.select_calls += 1
...         return 'OK', [b'2']
...     def response(self, name):
...         assert name == 'UIDVALIDITY'
...         return name, [str(self.validity).encode()]
...     def uid(self, command, *args):
...         if command == 'SEARCH':
...             assert args == (None, 'ALL')
...             return 'OK', [b'11 12']
...         assert command == 'FETCH'
...         uid, query = int(args[0]), args[1]
...         raw = self.messages[uid]
...         if query == '(UID FLAGS INTERNALDATE RFC822.SIZE)':
...             return 'OK', [b'1 (UID %d FLAGS (%s) INTERNALDATE " 2-Jan-2024 03:04:05 +0300" RFC822.SIZE %d)' % (uid, self.flags, len(raw))]
...         match = re.fullmatch(r'\(UID BODY\.PEEK\[\]<([0-9]+)\.([0-9]+)>\)', query)
...         assert match, query
...         offset, count = map(int, match.groups())
...         chunk = raw[offset:offset+count]
...         self.body_calls += 1
...         return 'OK', [(b'1 (BODY[]<%d> {%d}' % (offset, len(chunk)), chunk), b' UID %d)' % uid]
>>> area = TemporaryDirectory()
>>> base = Path(area.name)
>>> fake = Source()
>>> folders = [('INBOX', ['Inbox'])]
>>> report = capture(fake, base / 'spool', 'test-source', 'opaque-origin', folders)
>>> report['complete'], report['copied'], fake.body_calls
(True, 2, 2)
>>> mapping = json.loads((base / 'spool' / '.source.json').read_text())
>>> entry = next(iter(mapping['entries'].values()))
>>> entry['keywords'], entry['receivedAt'], entry['mailboxes']
({'$seen': True, '$flagged': True}, '2024-01-02T00:04:05Z', ['Inbox'])
>>> ingest(base / 'spool' / 'eml', base / 'stage.db', 'test-source')['new']
2
>>> replay = capture(fake, base / 'spool', 'test-source', 'opaque-origin', folders)
>>> replay['repeated'], replay['copied'], fake.body_calls
(2, 0, 2)
>>> reads = (fake.select_calls, fake.body_calls)
>>> lowered = capture(fake, base / 'spool', 'test-source', 'opaque-origin', folders, max_messages=1)
>>> lowered['complete'], lowered['snapshot_messages'], lowered['errors'][0]['reason']
(False, 2, 'message_limit_exceeded')
>>> failed_manifest = json.loads((base / 'spool' / '.source.json').read_text())
>>> failed_manifest['complete'], failed_manifest['source_errors'][0]['reason'], reads == (fake.select_calls, fake.body_calls)
(False, 'message_limit_exceeded', True)
>>> capture(fake, base / 'spool', 'test-source', 'opaque-origin', folders, max_messages=2)['complete']
True
>>> reads = (fake.select_calls, fake.body_calls)
>>> invalid_paths = ['A//B', '/leading', 'trailing/', 'A/./B', 'A/../B', 'x' * 201, 'я' * 101]
>>> for number, destination in enumerate(invalid_paths):
...     try:
...         capture(fake, base / f'bad-path-{number}', 'path', 'opaque-origin', [('INBOX', [destination])])
...     except SourceError as error:
...         assert str(error) == 'invalid_folder_mapping'
...     else:
...         raise AssertionError('invalid destination path accepted')
>>> reads == (fake.select_calls, fake.body_calls) and not any(base.glob('bad-path-*'))
True
>>> validate_destination_path('я' * 100)
>>> fake.validity = 18
>>> capture(fake, base / 'spool', 'test-source', 'opaque-origin', folders)['errors'][0]['reason']
'uidvalidity_changed'
>>> fake.validity = 17
>>> damaged = next((base / 'spool' / 'eml').iterdir())
>>> _ = damaged.write_bytes(b'damaged')
>>> capture(fake, base / 'spool', 'test-source', 'opaque-origin', folders)['errors'][0]['reason']
'spool_integrity_error'
>>> constrained = capture(fake, base / 'quota', 'quota', 'opaque-origin', folders, max_bytes=45)
>>> constrained['complete'], constrained['copied'], constrained['errors'][0]['reason']
(False, 1, 'spool_size_limit_exceeded')
>>> resumed = capture(fake, base / 'quota', 'quota', 'opaque-origin', folders)
>>> resumed['complete'], resumed['copied'], resumed['repeated']
(True, 1, 1)
>>> fake.flags = b'\\Seen custom-keyword'
>>> partial = capture(fake, base / 'flags', 'flags', 'opaque-origin', folders)
>>> partial['complete'], sorted(set(e['reason'] for e in partial['errors']))
(False, ['unmapped_source_flags'])
>>> calls = fake.body_calls
>>> mapped = capture(fake, base / 'flags', 'flags', 'opaque-origin', folders, keyword_map={'CUSTOM-KEYWORD': 'Project:Alpha', '\\Junk': '$junk', '\\NotJunk': '$notjunk'})
>>> mapped['complete'], mapped['repeated'], fake.body_calls == calls
(True, 2, True)
>>> result = json.loads((base / 'flags' / '.source.json').read_text())
>>> next(iter(result['entries'].values()))['keywords']
{'$seen': True, 'project:alpha': True}
>>> result['keyword_map']['\\junk']
'$junk'
>>> try:
...     capture(fake, base / 'invalid', 'invalid', 'opaque-origin', folders, keyword_map={'custom-keyword': 'contains a space'})
... except SourceError as error:
...     print(error)
invalid_keyword_map
>>> (base / 'invalid').exists(), fake.body_calls == calls
(False, True)
>>> mailbox_argument('Projects & "Planning"')
'"Projects &- \\"Planning\\""'
>>> mailbox_argument('Тест').isascii()
True
>>> decode_mailbox(b"&ATE-nbox") == "\u0131nbox"
True
>>> decode_mailbox(b"inbox") == "INBOX"
True
>>> class FlaggedFetch:
...     def uid(self, command, uid, query):
...         return 'OK', [b'1 (FLAGS (\\Seen UID 99 RFC822.SIZE 1) UID 11 INTERNALDATE " 2-Jan-2024 03:04:05 +0300" RFC822.SIZE 42)']
>>> fetch_metadata(FlaggedFetch(), 11)
(42, ['\\Seen', 'UID', '99', 'RFC822.SIZE', '1'], '2024-01-02T00:04:05Z')
>>> class Listing:
...     def list(self, reference, pattern):
...         assert (reference, pattern) == ('""', '"*"')
...         unicode_name = mailbox_argument('Проект')[1:-1].encode()
...         return 'OK', [b'(\\Noselect) "." "Container"', b'(\\HasNoChildren) "." INBOX', b'() "." "Projects.2024"', (b'() "." {%d}' % len(unicode_name), unicode_name), b'']
>>> discovered, inventory = discover_folders(Listing())
>>> discovered
[('INBOX', ['INBOX']), ('Projects.2024', ['Projects/2024']), ('Проект', ['Проект'])]
>>> inventory[0]['selectable'], inventory[0]['delimiter']
(False, '.')
>>> class Ambiguous:
...     def list(self, *args):
...         return 'OK', [b'() NIL "literal/slash"']
>>> try:
...     discover_folders(Ambiguous())
... except SourceError as error:
...     print(error)
folder_mapping_required
>>> discover_folders(Ambiguous(), {'literal/slash': ['Literal slash']})[0]
[('literal/slash', ['Literal slash'])]
>>> internal_date('01-Jan-2024 01:00:00 +0300')
'2023-12-31T22:00:00Z'
>>> auth = base / 'credentials.json'
>>> _ = auth.write_text('{"username":"synthetic","password":"not-a-real-password"}')
>>> auth.chmod(0o600)
>>> credentials(auth)['username']
'synthetic'
>>> auth.chmod(0o644)
>>> try:
...     credentials(auth)
... except SourceError as error:
...     print(error)
private_regular_file_required
>>> area.cleanup()

```
