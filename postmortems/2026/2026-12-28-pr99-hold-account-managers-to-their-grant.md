---
pr: 99
title: "fix(access): hold account managers to their grant where no extractor does"
date: 2026-12-28
area: access
crates:
  - "entity_access_inbound"
  - "messages_core"
  - "messages_inbound"
  - "properties_inbound"
  - "channels_inbound"
  - "documents_inbound"
  - "account_manager_scope"
paths:
  - "crates/entities/access/entity_access/inbound/src/axum_extractors/principal.rs"
  - "crates/comms/messages/inbound/src/axum_router.rs"
  - "crates/databases/properties/inbound/src/axum_router/extract.rs"
  - "crates/databases/properties/inbound/src/axum_router/entities.rs"
  - "crates/comms/channels/inbound/src/axum_router.rs"
  - "crates/documents/documents/inbound/src/axum_router/comment_on_text.rs"
  - "crates/types/models/account_manager_scope/src/catalog.rs"
severity: user-facing
source: written
---

## Symptom

An account manager reached items outside the scopes the person granted. It
needed the item's id, and the person's own access to the item still applied.

- With only channels it could read, write, edit and delete the discussions on
  documents, tasks, initiatives, customer records and calls. With only
  documents or tasks it could read and post in channels.
- With documents, tasks or databases it could read and change the properties of
  any other kind of item, such as a mail thread or a customer record.
- With channels it could share items of any kind with a channel's members, by the
  share route or by naming them in a message, change a document's mentions, and
  read the comments elsewhere that refer to an item.
- With only documents it could open a task by its team number and comment on it.

## Root cause

The route catalog admits a manager when its grant has any of the kinds a path
can serve, because the path alone doesn't tell them apart. The access extractor
of the item then checks the kind it loaded. Some handlers have no such
extractor and make their receipt by hand, since the item is in the body, behind
a property's id or of a kind the path only names: the messages router, the two
bulk property routes, the delete of a property by its id, the task lookup by
number and the comment on a text. None of them looked at the grant.

## Fix

- The functions that make a receipt for a message or a property refuse a manager
  whose grant doesn't reach the kind, with the extractors' own table. The
  messages routes name the missing scope in the response header, as others do.
- The route that shares an item with a channel is refused to every manager, like
  adding a participant, because it outlasts the manager. A manager's message
  can't attach an item outside its grant, and records no mention of one.
- A document's mentions need documents or tasks, and references come back only
  from kinds of item in the grant.
- The lookup by team number needs tasks. A comment on a text checks the
  document's real kind once it is loaded.

Initiatives, customer records and calls are in no scope, so their discussions
are closed to every manager.

A discussion or a property names only a document, not whether it is a task, so
there a manager with documents still reaches a task's, and the other way round.
The lists of a person's documents also hold both kinds.

A comment on a text can still record a mention of an item outside the grant,
which gives nobody access. A manager can still give a channel access to an item
inside its grant, by a message or by the item's own sharing settings.

## How it was found

Review of the row that classifies a new discussion route.

## Prevention

`an_account_manager_reaches_only_the_parents_its_grant_covers`,
`an_account_manager_gets_receipts_only_for_the_kinds_its_grant_covers`,
`an_account_manager_cannot_share_an_item_with_a_channel`,
`an_account_managers_message_shares_nothing_outside_its_grant`,
`a_channels_manager_changes_no_mentions_of_a_document` and
`a_channels_manager_sees_no_references_from_outside_channels`. The task lookup by
number and the comment on a text have no test of their own. A handler that makes a
receipt by hand uses one of the functions above or calls `refuse_out_of_scope`.

## Prior art

- `02fb34f154` added the check to the extractors and to the properties
  extractor; the handlers that make receipts by hand were missed.
- `2026-12-10-pr688-refuse-account-manager-keys-on-routes-that-outlast-revocation-or-move-money.md`:
  a path open to `AnyPrincipal` serves a manager key as the person.
- `2026-12-10-pr684-treat-account-manager-keys-as-programs-not-the.md`: test each
  guard with a manager credential.
