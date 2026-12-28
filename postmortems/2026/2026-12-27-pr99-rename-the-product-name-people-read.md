---
pr: 99
title: "fix(rebrand): rename the product name in text people read"
date: 2026-12-27
area: rebrand
crates:
  - "rox_rebrand"
  - "web"
  - "invite_email"
  - "mcp_auth_proxy_service"
  - "calendar_events_core"
paths:
  - "tooling/rox_rebrand/visible_name.py"
  - "apps/web/src"
  - "apps/web/tauri"
  - "crates/email/invite_email/templates"
  - "services/mcp_auth_proxy_service/src/domain/client_name.rs"
  - "crates/calendar/calendar_events/core/src/meeting_links.rs"
severity: user-facing
source: written
---

## Symptom

- The browser tab, dialogs, notifications, about twenty translations and the
  names under the phone and desktop app icons said "Macro".
- So did invitations, digests, sign-in codes and the pages where people sign in
  and allow an app access. The agent introduced itself by the old name.
- An outside app could register as "Rox Support" or "Rox Agent". The page that
  asks a person to allow access then showed that name as if it were ours.

## Root cause

The rebrand engine renamed identifiers, domains and packages. It renamed the
bare word only in page titles, because the word is also data: ids of saved
themes, a line in calendar events, a class in the SDK. Nothing listed what it
had skipped, so `check-old-brand.sh` passed.

The names an outside app may not take were a list of old names. The three that
came from constants followed the rename and the other five did not.

## Fix

`visible_name.py` knows the folders where the word is text and the few values
in them that are data, and renames the rest. It covers the web, phone and
desktop apps, the mail the server sends, the sign-in pages and what the agent is
told about the product. New calendar events say "Join Rox call"; events written
before still read correctly, because the reader accepts both lines. Both the new
and the old product names are reserved.

The website, the tool descriptions and server errors outside these folders
still have the old name.

## How it was found

A browser check of the release candidate saw the old name in the tab.

## Prevention

`check-old-brand.sh` runs the module as a list of leftovers and fails on any.
`test_the_name_people_read_is_renamed` and `test_the_name_stays_where_it_is_data`
hold the two sides. `names_claiming_to_be_rox_itself_are_reserved` covers the
reserved names and `the_join_line_an_event_got_before_the_rename_goes_too` the
older calendar events.

## Prior art

- `postmortems/2026/2026-12-27-pr99-rename-names-inside-patterns.md`: names
  inside patterns were skipped by the same engine.
- `d2e68adc6d`: the engine renamed a name that belongs to someone else, which
  is why the module lists what it leaves alone.
- Migration `20261118000000`: bots stored in the database were renamed before.
