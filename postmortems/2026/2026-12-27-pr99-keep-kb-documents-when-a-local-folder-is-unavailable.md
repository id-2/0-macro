---
pr: 99
title: "fix(kb): keep documents when a watched local folder is unavailable"
date: 2026-12-27
area: "kb"
crates:
  - "kb_capture"
paths:
  - "crates/documents/kb_capture/src/local_index.rs"
  - "apps/web/tauri/src-tauri/src/desktop/kb_local_index.rs"
  - "apps/web/src/lib/tauri/kb-local-index.ts"
severity: user-facing
source: written
---

# fix(kb): keep documents when a watched local folder is unavailable

[#99](https://github.com/rox-one/rox/pull/99).

## Symptom

Knowledge Base documents made from a watched local folder could be deleted
while the files still existed. It happened when the folder held more files than
the scan limit, or when its disk was disconnected and left an empty folder
behind. A folder that was unavailable at launch was also forgotten, so picking
it again added every file a second time. One unreadable file made the whole
folder fail to index.

## Root cause

A file missing from the latest scan was taken as deleted. The scan did not say
whether it had seen every file: it stopped silently at the limit and skipped
entries it could not read. The app applied the same rule after a restart, when
it compares its saved records with a fresh scan.

## Fix

- A rescan reports a file as removed only when the filesystem says it is gone.
- A folder that turns up empty is an error, and nothing is removed. The watcher
  naming the only file of a folder still counts as a deletion.
- The scan reports whether it was complete. After a restart the app removes
  records only for a complete scan that found at least one file.
- Unreadable files and subfolders make a scan incomplete instead of failing it.
- A folder that can't be read at launch keeps its registration and its ID.

Known limits:

- Deleting every file of a folder at once keeps the documents; they are removed
  in the Knowledge Base.
- Files deleted while the app is closed keep their documents when the next scan
  is incomplete.
- A second disk mounted inside the watched folder is not recognised. Files on
  it still count as deleted when it is disconnected.
- A watcher may not resume when a disk returns while the app runs. A restart
  resumes it.

## How it was found

Code review of the merged local folder sync.

## Prevention

Tests cover a scan that stops at the limit, a folder that turns up empty, the
last file deleted, an incomplete scan after a restart, and a folder that is
unavailable at launch.

## Prior art

- `2026-12-13-pr1394-recover-from-outlook-calendar-view-timeouts.md`: a partial
  scan must not retire events it did not see.
- `2026-12-12-pr1168-drop-companies-and-people-a-device-cached-before-the-sync-repair-once-a-teammate-can-no-longer-see-them.md`:
  only a complete listing may decide that a record is gone.
- `2026-12-11-pr905-drop-outlook-mail-deleted-for-good-instead-of-showing-it-as-archived.md`:
  a failed folder read keeps the last known IDs.
