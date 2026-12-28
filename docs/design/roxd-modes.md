# RoxD storage modes: local, cloud, hybrid

**Status:** proposal, nothing here is built. It describes where data lives in
each mode, how a person moves between modes, and how the site opens the desktop
app. Which local services exist, how they are installed and what
`*.rox.local` answers belong to the local installation design.

Two choices are already fixed: in hybrid mode a person picks which personal data
goes to the cloud, and a conflict keeps both versions.

## The three modes

| | Cloud | Hybrid | Local |
| --- | --- | --- | --- |
| Source of truth, shared workspace | Cloud | Cloud | None: a read-only copy from the day of leaving |
| Source of truth, personal data | Cloud | This computer; the cloud holds copies of chosen items | This computer |
| What the disk holds | A cache and unsent edits | Full copy of shared data and all personal data | All personal data |
| Works without a network | What the cache holds | Everything on disk | Everything on disk |
| Leaves the computer | Everything | Shared data and chosen personal items | Nothing from this store |
| The computer is lost | Nothing is lost | Unchosen personal data is lost without a backup | Everything is lost without a backup |

A mode belongs to one account on one computer. Another computer of the same
person has its own mode, and local data does not travel between them.

A mode says where data is stored. Where an agent runs and which model reads the
text is a separate choice made per session. In local mode a cloud model still
receives the text it is given, so the session screen has to say so.

## Where each kind of data lives

| Data | Hybrid | Local |
| --- | --- | --- |
| Shared documents, tasks, projects, channels, files | Cloud, with a full local copy | Read-only copy |
| Personal documents, notes, tasks, files | Local; per-section switch, with an exception per item | Local |
| History of agent sessions | Local; same choice | Local |
| Unsent drafts | Local; sent with the item they belong to | Local |
| Look and layout settings | Local; same choice | Local |
| Folders indexed in place | The folder stays where it is; paths are never sent | Same |
| Mail, calendar, messengers | Cloud, because the cloud talks to the provider | Not available |
| Team vault (passwords) | Cloud only; values are never written to the local store | Not available |
| Device pairing, session tokens, keys | This computer's own secret storage; never synchronised, copied or exported | Same |
| Billing, membership, access | Cloud | Not available |

- A personal item is local unless chosen. The choice is visible on the item.
- Sharing a local item puts it in the cloud. The app says so and waits for a yes.
- Turning the choice off stops sending. The cloud copy stays until the person
  deletes it as a separate step, even if the item is then deleted here.
- In hybrid mode, deleting only the cloud copy leaves the item here, turns its
  choice off and tells the person. Two computers of one person therefore do not
  delete each other's personal items.
- The names, number and size of unchosen items are not sent either.

## The saved choice

`storage-mode.json` sits beside the data file, in the account's own folder inside
the RoxD folder, so two accounts on one computer have two records. It is not part of
`macrod.toml`: that file rejects unknown keys
(`crates/ai/roxd/cli/src/config.rs`), so an older RoxD would stop reading its
settings after a rollback.

| Field | Meaning |
| --- | --- |
| `schema` | Version of the file |
| `mode` | The mode in force: `local`, `cloud` or `hybrid` |
| `state`, `target`, `move` | `settled`, or `switching`, where to, and which confirmed plan |
| `revision` | Grows by one with each write; a writer names the one it read |
| `account` | Opaque fingerprint of the account, never an email |
| `storeId` | The data file this choice belongs to |
| `confirmation` | Which confirmation set the mode, and when |

The file also carries a checksum. A second copy beside it always holds the last
settled choice, and the data file remembers that a mode was once in force.

1. Only the desktop app writes it, and only after a person confirms. RoxD and the
   local services read it.
2. A new mode needs its own confirmation. An update, a sign-in, a link, an
   installer or a network failure cannot change it.
3. No file and no mark in the data file means "not chosen". An existing
   installation keeps working as it does today, and settings say so.
4. A damaged or lost file, or one from a newer app, means "unknown". Nothing is
   sent, local data stays readable, and the app offers the last settled mode for a
   yes. It does not apply that mode by itself. If the mode would send personal
   items that are not in the cloud yet, the yes covers a list of their names.
5. A record for another account or another data file is neither used nor
   overwritten.

## Synchronisation and conflicts

Every send passes one check that reads the account, the data file, the mode, the
item's scope and the person's choice. No other code path may send local data. Each
step of a move passes it too, so a move started by one account cannot be continued
or cancelled by another. The check runs again after every wait for the network: if
the record changed meanwhile, the round stops and nothing more is sent.

The order is pull, resolve, push. A write names the cloud revision it started from
and has an operation id made from its content, so a repeated request changes
nothing. Unsent edits have no expiry date.

| Both sides did something | Result |
| --- | --- |
| Edited different lines of a text | One merged text |
| Edited the same line, title or file | The cloud version keeps its place; this computer's version becomes an item beside it |
| Deleted there, edited here | The edit is kept as an item of its own |
| Edited there, deleted here | The edit wins; the person is told |
| Access withdrawn, edits unsent | Shared data leaves the computer; the unsent version stays as a private local item |
| Access given back | The whole shared workspace is read again, not only what is new |

A copy is as visible as its original, except when access was withdrawn. People typing in the
same document while connected merge as they do now. The rule for the same line
applies to edits made while disconnected.

A missing folder, disk or data file is an error. It is never read as "everything
was deleted": only an explicit deletion by a person deletes in the cloud.

## Moving between modes

1. **Plan.** The app lists by name what will leave the computer, what will be
   downloaded, which waiting deletions will reach the cloud and what becomes
   read-only, with the space needed.
2. **Confirmation** covers what leaves the computer or disappears from it. If that
   part of the list changes, it is shown again. What arrives may change freely,
   because colleagues keep working.
3. **Copy.** The old mode stays in force and people can keep working. Unsent edits
   are delivered first; without a network the move does not start.
4. **Compare** every item here with its copy in the cloud. An edit made during the
   copy sends the move back to step 3. A new personal item, or access withdrawn so
   that read-only copies would go away, sends it back to step 2.
5. **Change.** One atomic write of the record sets the new mode. The last check and
   this write happen with no edits accepted in between.

The source is not deleted. Removing the old copies is a separate action with its
own list. A move that is interrupted continues from its journal after a restart,
and can be cancelled until step 5. Turning an item off during a move also takes it
out of the move. If two windows start a move, only the recorded one goes on.
Cancelling lists the personal items that already
have a copy in the cloud and offers to delete those copies.

| Move | What is particular |
| --- | --- |
| Not chosen → any mode | The same five steps, starting from cloud, because that is how Rox works today. Cancelling leaves the account in the cloud, and the screen says so |
| Cloud → hybrid | Personal items already in the cloud stay synchronised until the person turns that off; new ones are local |
| Cloud or hybrid → local | Shared data becomes a read-only copy that cannot be edited or removed item by item; every earlier agreement to upload ends |
| Local → hybrid | The shared workspace is downloaded; personal data stays local, except items the list names |
| Local or hybrid → cloud | Uploads all personal data, so the list of names is shown first. Personal items removed only here, before or during the move, come back from the cloud, and the person is told |

## Setting up the local services

The app reads one status per service before a move to local or hybrid: name,
state, version, data format version, and whether it works without a network. A
required service that is not ready stops the move before anything is copied.

The local document service needs a pinned version. A newer runtime can rewrite its
tables in place, after which the older one does not start. Before an update the app
exports the documents and keeps the old data. Data in a newer format is not opened
or changed by an older app.

## Opening the desktop app from the site

After sign-in the site offers "Open in the app" and "Continue in the browser". Both
stay on the page, because a browser does not report whether an app is installed.
If the window is not left within a few seconds, a hint about installing appears.

The link is `rox:///open?v=1&to=<screen>&s=<salt>&a=<fingerprint>`.

- It has no token, signs nobody in, changes no mode and starts no service. An
  `open` link used twice, or made by someone else, can only open a screen.
- The sign-in return, `/login?token=`, shares the scheme and does redeem a code.
  The app must accept it only for a sign-in it started itself, by a one-time value
  kept in the app and compared on return. That belongs to the sign-in work and is
  not checked here.
- `to` is one of a list of app screens. Sign-in, settings, pairing and service
  control are not on it. An unknown field makes the app refuse the link.
- `a` is a salted hash of the account. If the app is signed in as someone else, it
  asks which account to use. If nobody is signed in, it shows its own sign-in.

## What the code does today

| Finding | Where | Consequence |
| --- | --- | --- |
| Unsent document edits are dropped after 7 days, while the saved snapshot still shows them. Later edits depend on the dropped ones, so the server cannot apply them | `WAL_TTL_MS` in `packages/collaboration/src/collab/wal.ts`; shallow snapshot in `engine.ts` | Silent loss in every mode; blocks hybrid |
| Snapshots and unsent edits are stored under the document id only, and signing out does not clear them | `wal.ts`, `snapshot-store.ts`; `apps/web/src/lib/core/auth/logout.ts` | On a shared computer the next account can find them |
| Documents open without a network only in the mobile apps | `offline-context-runtime.ts` | The desktop app has no offline documents |
| The desktop app returns from browser sign-in through `macro:///login`, but registers only the `rox` scheme | `native-auth.ts`; `tauri.conf.json` of both desktop builds | The sign-in code does not reach the app |
| RoxD stores no workspace data and has no mode | `crates/ai/roxd` | The local store is new work |

## Order of work

Each step can be released alone and leaves today's behaviour in place.

1. Stop dropping unsent edits by age. Store them under the account, and settle what
   signing out does with unsent work.
2. Let the authentication service accept `rox` as a return scheme beside `macro`
   (`services/authentication_service/src/api/login/sso.rs` accepts only `macro`
   today) and release it. Then switch the app to `rox:///login`, and add the open
   link.
3. Add the mode record, read only by settings. Everyone is "not chosen".
4. Offline documents on the desktop, under cloud mode.
5. The local store and the single send check, with nothing sent from it.
6. Hybrid for documents and notes, behind a flag; then tasks, projects and files.
7. Moves between modes, with plan, comparison and cancellation.
8. Local mode, once the local services report their status.
9. Backup to a folder the person picks. Local mode is not offered to everyone
   before this step.

**Migration.** Nobody is moved. Existing accounts stay in the cloud until they
choose. No server table changes before step 6; that step adds an operation id to
writes and keeps the old requests working. After a rollback an older app ignores
`storage-mode.json` and does not open the local store, so before step 6 the app has
to tell a person that an older version will not show their local data.

## How the rules were checked

A prototype outside the repository runs them on synthetic data: a file-backed
store, an HTTP server on the same machine and the collaboration package from this
repository. It covers the first choice, all six moves, edits, cancellation, a second
window and another account during a move, a process killed at five points of three
moves, a damaged or deleted record, lost answers, withdrawn access and every row of
the conflict table. Two independent reviews found 18 gaps in earlier versions; those
in the prototype now have a scenario each.
Forty-one rules were also broken on purpose, one at a time; each time a scenario failed.

It does not cover the real RoxD, the desktop app, the real sync service, large
data, two people typing at once, or system link handling on macOS, Windows and
Linux. The per-section choice, the yes before sharing, service readiness, the space
estimate and deleting old copies are described above and have no code in it.
Encryption of the local store is not designed here: until it is, the data is
as private as the computer's own disk and user account.
