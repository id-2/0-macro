---
pr: 33
title: "fix(extensions): let only team admins change a team's extension settings"
date: 2026-12-25
area: extensions
crates:
  - "document_storage_service"
paths:
  - "services/document_storage_service/src/extensions_runtime.rs"
severity: user-facing
source: written
---

## Symptom

Any member of a team could change the settings of an extension installed for
the whole team, such as where agent traces are exported or whether an action
review fails closed. Two settings saved at the same moment could also lose one
of the two.

## Root cause

Settings have two write routes. The management route requires a team admin or
owner. The runtime route that extension views call checked only that the
install is live and that the caller belongs to the team, which is the rule for
reading. It then read the settings object, changed one key in memory and wrote
the whole object back without a lock.

## Fix

`save_install_setting` requires the profile's own person or an admin or owner
of its team, and answers `forbidden` otherwise. It takes the profile lock that
the management service takes and merges the one key in a single upsert, so
concurrent saves of different keys all stay. The web app tells a refused
member that a team admin has to make the change. Settings of a team install,
display choices included, are shared by the team, so members no longer change
those either.

## How it was found

Code review of the merged extension platform, comparing the checks of the two
routes that write the same table.

## Prevention

Tests save a setting as a member and as an admin of a team, and save four
settings at once. When a second route writes a table, it needs the same check
as the first.

## Prior art

- #5126 and #9539 (upstream): a team-wide write was allowed on membership alone
  and gained an admin or owner check.
