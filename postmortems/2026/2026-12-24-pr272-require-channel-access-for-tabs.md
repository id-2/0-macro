---
pr: 272
title: "fix(channels): require channel access to read or change channel tabs"
date: 2026-12-24
area: "channels"
crates:
  - "complete_graph"
  - "channels_core"
  - "document_storage_service"
  - "@coparse/web"
paths:
  - "crates/graphql/complete_graph/src/channel_tabs.rs"
  - "crates/comms/channels/core/src/channel_tabs.rs"
  - "services/document_storage_service/src/api/graphql_soup.rs"
  - "apps/web/src/features/channels-view/"
severity: user-facing
source: written
---

# fix(channels): require channel access to read or change channel tabs

[#272](https://github.com/id-2/0-macro/pull/272).

## Symptom

The `channelTabs` query returned any channel's tabs, with their titles, links
and linked document ids, to a caller who knew the channel id, even without
signing in. Any signed-in user could add, reorder or delete tabs in any
channel.

## Root cause

The GraphQL route accepts anonymous requests, so each resolver has to check its
own access. The tab resolvers did not: the query checked nothing and the
mutations checked only that someone was signed in. The channels crate had an
`authorize_tab_mutation` rule with tests, but nothing called it, so the tests
passed while the rule had no effect.

## Fix

Every tab resolver now asks the shared entity access service for the viewer's
permission on the channel. Viewers who cannot see the channel are refused,
view-only viewers can read, members can add and reorder, and only a tab's
creator or a channel owner or admin can delete it, through
`authorize_tab_mutation`. Database errors are logged instead of being returned
to the client. The built-in tab kinds can no longer be created, because such a
tab could not be deleted. The web tab bar treated every failure as being
offline and kept the change locally; it now undoes a refused change and says
so. Unused persistence functions behind a feature that does not
exist are removed.

## How it was found

Code reading while reviewing merged changes. No evidence of use was looked for
in production data.

## Prevention

Schema-level tests run every tab operation as an anonymous caller, an outsider,
a view-only viewer, a member, the creator and an admin.

## Prior art

None found.
