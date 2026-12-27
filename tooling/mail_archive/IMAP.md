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
Provider OAuth app registration and Gmail consent are not part of this CLI;
the mail import wizard prepares this command, and its provider sign-in buttons
stay hidden until a provider app is configured.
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
RFC 6154 `\All` and `\Flagged` folders are virtual views of mail stored in other
folders, so discovery records them but does not select them unless the folder
map names them. Folders marked `\Sent`, `\Drafts` and `\Archive` get the fixed
destination names `Sent`, `Drafts` and `Archive`, which the import service maps
to its own system folders; a localized name such as `Sent Items` still lands
in Sent. Changing to this version changes discovered destinations, so an
unfinished `--all-folders` snapshot from an earlier version needs a new output.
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

The root mapping is a version 1 object containing `source_kind` (`"imap"`, or
`"gmail"` for the Gmail mode below),
`source_tag`, `complete`, `source_errors`, `warnings` and `entries`. Entry keys
are `archive.key(source_tag, "eml", relative_filename)`. Each entry carries
`mailboxes`, `keywords`, `receivedAt`, `sha256`, `size`, `source_flags` and an
opaque `source_ref`. Top-level `keyword_map` records the explicit mapping.
`.source.json` lives outside `eml/`, so `archive.py` sees
only MIME files. Unknown flags are not silently discarded to make a job green.

The generic adapter preserves individual folder occurrences. The same MIME
bytes in two source folders produce two occurrence identities, even with an
identical Message-ID. Select the desired folder scope explicitly and review the
plan before importing overlapping views.

## Gmail labels and Outlook

`--provider gmail` defaults to `imap.gmail.com:993` and requires the server's
`X-GM-EXT-1` capability. Gmail shows one message in every label folder, so the
adapter never reads label folders. It snapshots the single `\All` folder, where
each message appears once, and fetches `X-GM-MSGID` and `X-GM-LABELS` with the
usual metadata. One message with labels A and B becomes one entry whose
`mailboxes` are `A` and `B`; `gmail_msgid` and the source `gmail_labels` stay in
the entry as provenance. Nested labels keep Gmail's `/` hierarchy. System labels
map to fixed folders: `\Inbox` to `Inbox`, `\Sent` to `Sent` and `\Draft` or
`\Drafts` to `Drafts`; `\Starred` is already the `\Flagged` keyword and
`\Important` has no folder. A message without any foldered label is in
`Archive`. Trash and Spam are outside All Mail and are not imported.

The snapshot freezes the UID list together with each UID's `X-GM-MSGID`, read
by one `UID FETCH 1:* (UID X-GM-MSGID)` after the search; if that read fails,
nothing is frozen and a retry searches again. The opaque occurrence identity is
the origin plus that ID,
not the folder UID, so later snapshots of the same account with the same
source tag name a message identically. A repeated ID inside one snapshot, or a
message whose ID differs from the frozen one, fails the snapshot instead of
importing a duplicate. Label names sent as IMAP literals are accepted.

`--all-labels` imports all of All Mail. Repeating `--label NAME` imports only
messages that carry at least one of these labels (`\Inbox` and other system
labels use their backslash names), and each still keeps all of its labels.
`--folder-map` then maps Gmail user label names to destination paths. The
label selection is part of the snapshot identity; a different selection needs
a new output directory. New label folders created later do not invalidate a
running snapshot.

```sh
python3 tooling/mail_archive/imap_source.py --provider gmail \
  --credentials /private/gmail-credentials.json \
  --source gmail-snapshot-1 --all-labels --output /private/gmail-snapshot
```

`--provider outlook` defaults to `outlook.office365.com:993` and uses the same
folder snapshot as any IMAP server, with password or XOAUTH2 bearer credentials.
Its special-use Sent, Drafts and Archive folders keep their roles.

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
its occurrence/deduplication policy in the transfer plan. For mail already
imported into Rox, use the catch-up below. There is no continuously updated
cursor; per-folder snapshots also are not an atomic account-wide point in time.

## Catch up after an import

A complete snapshot records a `source` object in `.source.json`: an opaque
digest of the account and source tag, and per folder its `UIDVALIDITY` and
highest UID. `rox_import.py plan` copies it into the import job, so the position
lives in Rox and not on this computer. To import only what arrived since:

```sh
python3 tooling/mail_archive/rox_import.py since /private/since.json \
  --api https://mail-api.example.invalid \
  --mailbox 00000000-0000-4000-8000-000000000001 \
  --credentials /private/session.json

python3 tooling/mail_archive/imap_source.py \
  --host imap.example.invalid --credentials /private/source-credentials.json \
  --source source-snapshot-1 --all-folders \
  --since /private/since.json --output /private/source-catch-up-1
```

Then stage, plan and apply that output as before, with a new archive and plan
file. Keep the source tag, host, port and username: another value names every
message differently, so it stops with `source_not_imported_before` instead of
importing the mailbox again. `since.json` holds digests only.

- Skipping uses occurrence keys, not UID ranges. A message is skipped when an
  earlier job of this inbox created it, even if its owner deleted it later, or
  when it failed for good. A message that was never uploaded, or that a rollback
  removed, is imported.
- When any folder's `UIDVALIDITY` changed, its UIDs name other messages. The
  whole selection is read again (`source_reset` in the report) and the service
  matches equal bytes in equal folders to earlier imports, so only the rest is
  uploaded. Gmail uses `X-GM-MSGID` and never needs this.
- With nothing new the snapshot completes empty and `plan` reports `nothing_new`.
- An IMAP message moved between source folders gets a new UID there and is
  imported as a new occurrence. A Gmail label change does not import it again.
- A job holds at most 1,000 messages, a catch-up too.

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
>>> from tooling.mail_archive.imap_source import capture, connect, decode_mailbox, fetch_metadata, mailbox_argument, internal_date, SourceError, credentials, discover_folders, list_token, load_since, source_identity, validate_destination_path
>>> from tooling.mail_archive.archive import ingest, key
>>> class LoginFixture(imaplib.IMAP4):
...     def __init__(self, *args, **kwargs):
...         self.state = 'NONAUTH'
...         self._encoding = 'ascii'
...     def _refresh_capabilities(self):  # newer imaplib asks again after LOGIN
...         pass
...     def _simple_command(self, command, *args):
...         assert command == 'LOGIN'
...         self.login_arguments = args
...         return 'OK', [b'synthetic login']
>>> login_name = 'synthetic "identity" \\ path'
>>> with patch('tooling.mail_archive.imap_source.BoundedIMAP', LoginFixture):
...     login = connect('127.0.0.1', 143, {'username': login_name, 'password': 'synthetic password'}, plain_loopback=True)
>>> sent_name = login.login_arguments[0]
>>> parsed_name, remainder, quoted = list_token(sent_name if isinstance(sent_name, bytes) else sent_name.encode())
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
>>> source_state = json.loads((base / 'spool' / '.source.json').read_text())['source']
>>> source_state == {'key': source_identity('opaque-origin', 'test-source'), 'kind': 'imap', 'reset': False, 'cursors': [{'folder': key('opaque-origin', 'INBOX'), 'uid_validity': 17, 'last_uid': 12}]}
True
>>> since_file = base / 'since.json'
>>> _ = since_file.write_text(json.dumps({'version': 1, 'kind': 'rox_import_since', 'sources': {source_state['key']: source_state['cursors']}, 'known': sorted(mapping['entries'])}))
>>> since_file.chmod(0o600)
>>> since = load_since(since_file, source_state['key'])
>>> try:
...     load_since(since_file, source_identity('opaque-origin', 'another-tag'))
... except SourceError as error:
...     print(error)
source_not_imported_before
>>> class Grown(Source):
...     messages = {**Source.messages, **{uid: b'Message-ID: <%d>\r\nSubject: New\r\n\r\nnew' % uid for uid in (13, 14, 15)}}
...     def uid(self, command, *args):
...         if command == 'SEARCH':
...             return 'OK', [b' '.join(b'%d' % uid for uid in self.messages)]
...         return super().uid(command, *args)
>>> grown = Grown()
>>> delta = capture(grown, base / 'delta', 'test-source', 'opaque-origin', folders, since=since)
>>> delta['complete'], delta['copied'], delta['already_imported'], delta['warnings'], grown.body_calls
(True, 3, 2, [], 3)
>>> delta_state = json.loads((base / 'delta' / '.source.json').read_text())
>>> len(delta_state['entries']), delta_state['source']['cursors'][0]['last_uid'], set(delta_state['entries']) & set(mapping['entries'])
(3, 15, set())
>>> retried = capture(grown, base / 'delta', 'test-source', 'opaque-origin', folders, since=since)
>>> retried['repeated'], retried['copied'], retried['warnings']
(3, 0, [])
>>> try:
...     capture(grown, base / 'delta', 'test-source', 'opaque-origin', folders)
... except SourceError as error:
...     print(error)
snapshot_configuration_changed
>>> empty = capture(fake, base / 'empty', 'test-source', 'opaque-origin', folders, since=since)
>>> empty['complete'], empty['snapshot_messages'], empty['already_imported']
(True, 0, 2)
>>> grown.validity = 18
>>> renamed = capture(grown, base / 'renamed', 'test-source', 'opaque-origin', folders, since=since)
>>> renamed['copied'], renamed['source_reset'], json.loads((base / 'renamed' / '.source.json').read_text())['source']['reset']
(5, True, True)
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
>>> class Roles:
...     def list(self, *args):
...         return 'OK', [b'(\\HasNoChildren) "/" INBOX', b'(\\All) "/" "[Gmail]/All Mail"', b'(\\Flagged) "/" "Starred"', b'(\\Sent) "/" "Sent Items"', b'(\\Drafts) "/" "Entw&APw-rfe"', b'() "/" "Clients/Acme"']
>>> discover_folders(Roles())[0]
[('Clients/Acme', ['Clients/Acme']), ('Entwürfe', ['Drafts']), ('INBOX', ['INBOX']), ('Sent Items', ['Sent'])]
>>> discover_folders(Roles(), {'[Gmail]/All Mail': ['Everything']})[0][0]
('Clients/Acme', ['Clients/Acme'])
>>> internal_date('01-Jan-2024 01:00:00 +0300')
'2023-12-31T22:00:00Z'
>>> auth = base / 'credentials.json'
>>> _ = auth.write_text('{"username":"synthetic","password":"not-a-real-password"}')
>>> auth.chmod(0o600)
>>> credentials(auth)['username']
'synthetic'
>>> from tooling.mail_archive.imap_source import gmail_all_mail, gmail_labels, require_gmail_extension
>>> class Gmail:
...     body_calls = 0
...     capabilities = b'IMAP4rev1 X-GM-EXT-1 AUTH=XOAUTH2'
...     messages = {
...         21: (b'1278455344230334865', b'(\\Inbox Work "Project/Alpha")', b'\\Seen', b'Message-ID: <labels>\r\nSubject: Labels\r\n\r\nlabels'),
...         22: (b'1278455344230334866', b'(\\Draft)', b'\\Draft', b'Message-ID: <draft>\r\nSubject: Draft\r\n\r\ndraft'),
...         23: (b'1278455344230334867', b'()', b'\\Seen', b'Message-ID: <archived>\r\nSubject: Archived\r\n\r\narchived'),
...     }
...     def capability(self):
...         return 'OK', [self.capabilities]
...     def list(self, reference, pattern):
...         return 'OK', [b'(\\HasNoChildren) "/" "INBOX"', b'(\\All \\HasNoChildren) "/" "[Gmail]/All Mail"', b'(\\Sent \\HasNoChildren) "/" "[Gmail]/Sent Mail"', b'(\\HasNoChildren) "/" "Work"']
...     def select(self, mailbox, readonly=False):
...         assert readonly and mailbox == '"[Gmail]/All Mail"', mailbox
...         return 'OK', [b'3']
...     def response(self, name):
...         return name, [b'5']
...     def uid(self, command, *args):
...         if command == 'SEARCH':
...             if args == (None, 'ALL'):
...                 return 'OK', [b' '.join(b'%d' % uid for uid in self.messages)]
...             assert args[:2] == (None, 'X-GM-LABELS'), args
...             wanted = args[2].strip('"').encode()
...             return 'OK', [b' '.join(b'%d' % uid for uid, m in self.messages.items() if wanted in m[1])]
...         assert command == 'FETCH'
...         if args == ('1:*', '(UID X-GM-MSGID)'):
...             return 'OK', [b'%d (X-GM-MSGID %s UID %d)' % (n, m[0], uid) for n, (uid, m) in enumerate(self.messages.items(), 1)]
...         uid, query = int(args[0]), args[1]
...         msgid, labels, flags, raw = self.messages[uid]
...         if query == '(UID FLAGS INTERNALDATE RFC822.SIZE X-GM-MSGID X-GM-LABELS)':
...             return 'OK', [b'1 (X-GM-MSGID %s X-GM-LABELS %s UID %d FLAGS (%s) INTERNALDATE " 2-Jan-2024 03:04:05 +0300" RFC822.SIZE %d)' % (msgid, labels, uid, flags, len(raw))]
...         offset, count = map(int, re.fullmatch(r'\(UID BODY\.PEEK\[\]<([0-9]+)\.([0-9]+)>\)', query).groups())
...         chunk = raw[offset:offset+count]
...         self.body_calls += 1
...         return 'OK', [(b'1 (BODY[]<%d> {%d}' % (offset, len(chunk)), chunk), b' UID %d)' % uid]
>>> gmail = Gmail()
>>> require_gmail_extension(gmail)
>>> all_mail = gmail_all_mail(discover_folders(gmail, inventory_only=True)[1])
>>> all_mail
'[Gmail]/All Mail'
>>> report = capture(gmail, base / 'gmail', 'gmail-source', 'opaque-gmail', [(all_mail, None)], gmail={'labels': None})
>>> report['complete'], report['copied'], gmail.body_calls
(True, 3, 3)
>>> gmail_manifest = json.loads((base / 'gmail' / '.source.json').read_text())
>>> gmail_manifest['source_kind']
'gmail'
>>> sorted(e['source_ref'] for e in gmail_manifest['entries'].values()) == sorted(key('opaque-gmail', 'gmail', m[0].decode()) for m in Gmail.messages.values())
True
>>> sorted((e['mailboxes'], sorted(e['keywords'])) for e in gmail_manifest['entries'].values())
[(['Archive'], ['$seen']), (['Drafts'], ['$draft']), (['Inbox', 'Project/Alpha', 'Work'], ['$seen'])]
>>> again = capture(gmail, base / 'gmail', 'gmail-source', 'opaque-gmail', [(all_mail, None)], gmail={'labels': None})
>>> again['complete'], again['copied'], again['repeated'], gmail.body_calls
(True, 0, 3, 3)
>>> selected = capture(gmail, base / 'gmail-work', 'gmail-work', 'opaque-gmail', [(all_mail, None)], gmail={'labels': ['Work', '\\Inbox'], 'label_map': {'Work': ['Projects/Work']}})
>>> selected['copied'], [e['mailboxes'] for e in json.loads((base / 'gmail-work' / '.source.json').read_text())['entries'].values()]
(1, [['Inbox', 'Project/Alpha', 'Projects/Work']])
>>> gmail_since = {'validity': {key('opaque-gmail', all_mail): 4}, 'known': sorted(gmail_manifest['entries'])}
>>> Gmail.messages[24] = (b'1278455344230334868', b'(\\Inbox)', b'', b'Message-ID: <new>\r\nSubject: New\r\n\r\nnew')
>>> caught_up = capture(gmail, base / 'gmail-new', 'gmail-source', 'opaque-gmail', [(all_mail, None)], gmail={'labels': None}, since=gmail_since)
>>> caught_up['copied'], caught_up['already_imported'], caught_up['source_reset']
(1, 3, False)
>>> try:
...     capture(gmail, base / 'gmail-work', 'gmail-work', 'opaque-gmail', [(all_mail, None)], gmail={'labels': ['Work']})
... except SourceError as error:
...     print(error)
snapshot_configuration_changed
>>> gmail_labels(b'1 (X-GM-LABELS (\\Important "UID 5 (x)" &BB8EQAQ+BDUEOgRC-) UID 7)')
(['\\Important', 'UID 5 (x)', 'Проект'], b'1 ( UID 7)')
>>> from tooling.mail_archive.imap_source import fetch_gmail_metadata
>>> class LiteralLabel:
...     def uid(self, command, uid, query):
...         return 'OK', [(b'1 (X-GM-MSGID 9 X-GM-LABELS (\\Inbox {10}', b'Say "hi" \\'), b') UID 7 FLAGS () INTERNALDATE " 2-Jan-2024 03:04:05 +0300" RFC822.SIZE 3)']
>>> from tooling.mail_archive.imap_source import fetch_gmail_ids
>>> class Unsolicited:
...     def uid(self, *args):
...         return 'OK', [b'4 (UID 21 FLAGS (\\Seen))', b'4 (X-GM-MSGID 77 UID 21)']
>>> fetch_gmail_ids(Unsolicited(), [21])
{'21': '77'}
>>> fetch_gmail_metadata(LiteralLabel(), 7)
(3, [], '2024-01-02T00:04:05Z', '9', ['\\Inbox', 'Say "hi" \\'])
>>> gmail.capabilities = b'IMAP4rev1 AUTH=PLAIN'
>>> try:
...     require_gmail_extension(gmail)
... except SourceError as error:
...     print(error)
gmail_extension_unavailable
>>> auth.chmod(0o644)
>>> try:
...     credentials(auth)
... except SourceError as error:
...     print(error)
private_regular_file_required
>>> area.cleanup()

```
