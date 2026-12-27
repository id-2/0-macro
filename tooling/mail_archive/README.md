# Offline mail archive transfer

Use Python 3.12+ and a private directory on an encrypted local disk. Start with
small, trusted, stationary test exports. Keep the inputs, SQLite file and
output outside version control. The database and output contain plaintext.
Use one database per owner. Anyone with the file can read all sources in it.

Run from the repository root. The input directory must exist. Choose a new
output directory and a database outside the input. Use an opaque, stable
source tag per snapshot. The command never needs a password or a network.

```sh
python3 tooling/mail_archive/archive.py ingest eml sample ./input ./archive.db
python3 tooling/mail_archive/archive.py export ./archive.db ./restored
```

## Input and identity

- `eml` reads individual EML files recursively. Identity uses the source tag,
  format and relative path. A renamed file is a new record.
- `proton` reads a decrypted export with exactly one version 1
  `labels.json`, plus matching `<ID>.eml` and `<ID>.metadata.json` files.
  Only a version 1 payload with matching ID and integer WriterType 0 is
  accepted. Identity uses the source tag, format and ID. Keep the catalogue
  and sidecars byte-for-byte. Unknown writers and incomplete pairs require
  review. This command does not decrypt messages or apply folder rules.
- `mboxrd` reads `.mbox` or `.mboxrd` with an unescaped From-space line
  before each message. The envelope line is removed and one layer of
  From-space quoting is reversed. All trailing empty lines are retained.
  Identity includes the relative path and zero-based position. Only use
  this mode for known mboxrd files. Other dialects may split incorrectly.

The limit is 32 MiB **per message or metadata file**. Mboxrd is streamed,
so the whole archive can be larger. An oversized or malformed record is
reported separately and later records are still considered. EML files are
read into memory one at a time. A successful MIME parse and transfer decoding catch
common defects but do not validate all possible messages or attachments.
Never open untrusted contents with a renderer during validation.

Each accepted occurrence commits separately. Distinct occurrences with
identical bytes share storage. The Message-ID header never identifies an
occurrence. Replaying the same input verifies existing bytes. A changed
occurrence reports a conflict and keeps the previous copy. Removing a
source file has no effect on earlier copies.

## Reading the result

A JSON summary reports new and repeated messages, other files and errors
by opaque reference. Exit 0 means the command finished for this input.
Exit 2 means a partial import, including unrecognized files. Exit 1 means
a failed operation. Inspect errors before retrying on the same snapshot.
Previously committed messages survive an interruption.

Export reads the entire database in one snapshot. It writes fresh EML and
sidecar files under opaque names, checks their SHA-256 after writing, and
writes a manifest last. Metadata entries refer to their labels file.
This is a neutral export. It does not recreate the source directory layout
or a provider backup. Discard incomplete output after a failed export.
Compare hashes and counts against an independent inventory. The manifest
alone cannot prove completeness, authenticity or delivery to a mailbox.

## Network transfer

[TRANSFER.md](TRANSFER.md) describes planning and verifying delivery to an
explicit JMAP account with a durable journal. [IMAP.md](IMAP.md) describes
read-only source snapshots. The commands are opt-in and keep credentials
separate from both the archive and its manifest.

## Reproduce the connected browser verification

`verify_browser_import.py` imports EML files through the real import panel, in
Chromium, into a real `email_service` with its own database and object storage.
It needs Chromium for Playwright, `psql`, `redis-server`, `moto_server`
(`pip install 'moto[s3,sqs,server]'`), a debug build of the service, the built
settings fixture, and a local, fully migrated database whose role may create
databases. Build the fixture from `apps/web`:

```sh
just ensure-cache-wasm
bunx --bun vite build --config tests/functional/vite.config.ts
```

Then, from the repository root:

```sh
cargo build -p email_service
python3 tooling/mail_archive/verify_browser_import.py \
  --service target/debug/email_service \
  --page apps/web/node_modules/.functional-dist \
  --database-url "$DATABASE_URL" --sizes 10,100,1000
```

The database is only a template: the run works in a copy and drops it. All
listeners are on loopback, mail is synthetic, and the other services the email
service calls are stand-ins that answer `{}`. With `pg_stat_statements` in
`shared_preload_libraries`, the run also reports database work. Set
`PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH` to use a browser that is already installed.

Every check prints one JSON line and the last one is `{"ok":true}`. The
[validation record](../../docs/historical-mail-import-validation.md) holds the
observed results and what they do not cover.

## Executable example

From the repository root run
`python3 -B -m doctest tooling/mail_archive/README.md`. This uses a temporary
directory and synthetic messages. The two messages share a Message-ID.

```pycon
>>> from pathlib import Path
>>> from tempfile import TemporaryDirectory
>>> from tooling.mail_archive.archive import ingest, export
>>> area = TemporaryDirectory()
>>> base = Path(area.name)
>>> source, db, out = base / "in", base / "stage", base / "out"
>>> source.mkdir()
>>> header = b"Message-ID: <same>\r\nSubject: Sample\r\n\r\n"
>>> originals = [header + b"first", header + b"second"]
>>> for n, value in enumerate(originals):
...     _ = (source / f"{n}.eml").write_bytes(value)
>>> ingest(source, db, "sample")["new"]
2
>>> ingest(source, db, "sample")["repeat"]
2
>>> _ = (source / "0.eml").write_bytes(header + b"changed")
>>> _ = (source / "bad.eml").write_bytes(b"Content-Transfer-Encoding: base64\r\n\r\n!!!!")
>>> report = ingest(source, db, "sample")
>>> report["ok"], sorted(row["reason"] for row in report["errors"])
(False, ['malformed_mime', 'source_conflict'])
>>> _ = (source / "0.eml").write_bytes(b"Content-Transfer-Encoding: base64\r\n\r\n!!!!")
>>> report = ingest(source, db, "sample")
>>> report["ok"], sorted(row["reason"] for row in report["errors"])
(False, ['malformed_mime', 'source_conflict'])
>>> _ = source.rename(base / "unavailable")
>>> export(db, out)["exported"]
2
>>> sorted(path.read_bytes() for path in out.glob("*.eml")) == originals
True
>>> area.cleanup()

```

An envelope can span several input chunks. It is consumed without buffering
the full line and does not count toward the message-size limit.

```pycon
>>> from tooling.mail_archive.archive import mboxrd_file
>>> with TemporaryDirectory() as temporary:
...     path = Path(temporary) / "long-envelope.mbox"
...     raw = b"Subject: Long envelope\n\n>From body\n"
...     _ = path.write_bytes(b"From " + b"x" * (1024 * 1024 + 32) + b"\n" + raw)
...     restored = list(mboxrd_file(path))
>>> restored == [(b"Subject: Long envelope\n\nFrom body\n", None)]
True

```

The verified archive can also be imported into the application's ordinary mail
view with `rox_import.py`. See [TRANSFER.md](TRANSFER.md#read-the-archive-in-the-application)
for the owner-session requirement, supported metadata, bounded batches and
independent original-byte verification. This path needs the historical import
API; it does not provision a mail host or configure incoming mail routing.
