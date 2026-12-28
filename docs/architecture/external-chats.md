# External chats

A chat from another messaging service that a person adds to Macro becomes an
`external_chat` entity: theirs, shared like any other entity, readable without
an account at the provider. The providers are WhatsApp, whose accounts are
linked as a device ([WhatsApp linked devices](whatsapp-linked-devices.md)),
and messengers a person reaches through a bot of their own
([Messenger bots](#messenger-bots)).

## Model

| Concept | Where |
| --- | --- |
| Entity | `EntityType::ExternalChat` (wire `external_chat`, GraphQL `EXTERNAL_CHAT`) |
| Provider | `entity_kind::ExternalChatProvider` (`whatsapp`, `telegram`, `max`, `vk_teams`, `bitrix24`, `lark`); `label()` names it for people |
| Kind | `entity_kind::ExternalChatKind` (`group`, `direct`) |
| Chat | `external_chat`: `provider`, `remote_id` (the provider's id; WhatsApp: a JID; bots: `<bot account id>:<chat id>`), `kind`, name, owner, `state`, history import (`backfill_*`) |
| People | `external_chat_person` (the provider's display name, verified Macro user); the provider names them and gives their picture for reads (`ChatProvider::people`) |
| Pictures | `picture_file_id` (a static file) on senders, people, members and the chat (`ChatProvider::pictures`): what the chat owner's provider account sees, `null` for initials. WhatsApp: `whatsapp_profile_picture`, imported to static files in DSS (`whatsapp_linked_core::pictures`) |
| Messages | `external_chat_message`: one row per `(chat, person, source id)`; `origin` is `remote`, `macro` or `history`; `kind` `message` or `system`; structured `rich` content and `mentions` (provider ids) |
| Reactions, poll votes | `external_chat_reaction`, `external_chat_poll_vote` (per person, latest revision wins) |
| Attachments | `external_chat_attachment` (one per source ordinal, a static file once `ready`); staged bytes in `external_chat_media_blob`; released files in `external_chat_file_deletion` |
| Read state | `external_chat_read_state` (monotone, per viewer) |

The provider owns everything about its accounts and transport (for WhatsApp:
`whatsapp_*` tables, including the per-account membership that decides who
may send). `external_chat_attachment` still carries the provider's download
state (account, sealed locator, claims).

## Access

Viewing uses ordinary entity sharing: `entity_access` grants (people, teams,
and channels through mentions), link and team sharing on the chat's
`SharePermission`, and access requests at `/entities/external_chat/{id}/...`.
The database holds the one view rule, `external_chat_access_level(chat_id,
sources)`; `external_chat_can_view` and `entity_access`
(`ExternalChatAccessLevelExtractor`, path parameter `chat_id`) both call it.
Only the person who added the chat owns it: they change team and link
sharing and remove it. Mentioning a chat in a channel message shares it with
the channel's current members (View) through the reference-sharing path
(`ReferencedShareItemType::ExternalChat`). Viewing never needs an account at
the provider. Deleting a chat (`cleanup_external_chat`) deletes its grants,
entity record and sharing settings.

## API

DSS serves the generic API at `/external-chats` (operation ids
`external_chat*`) and each provider's account API beside it (`/whatsapp`, `/messenger-bots`).

| Route | Purpose |
| --- | --- |
| `GET /external-chats` | chats the caller can view, with unread counts and send eligibility |
| `POST /external-chats` | add `{provider, remoteId, kind}` from the caller's own provider account |
| `GET`, `DELETE /external-chats/{chat_id}` | detail (`members`, sharing, limits); stop syncing (owner) |
| `GET /external-chats/{chat_id}/messages[/{message_id}]` | newest-first pages (`before` cursor) |
| `POST /external-chats/{chat_id}/messages/attachments` | attachment states by message id |
| `POST /external-chats/{chat_id}/read` | advance the viewer's read position |
| `GET`, `PATCH /external-chats/{chat_id}/permissions` | the Share dialog |
| `GET`, `POST /external-chats/{chat_id}/sends` | open sends; send from the caller's own account |
| `POST /external-chats/{chat_id}/attachments` | stage one file for a send |
| `POST /external-chats/{chat_id}/delivery` | send progress by intent or message id |

Summaries and details carry `provider` and `kind`. When the viewer can't
send, `sendReason` says why: `no_account`, `disconnected`, `not_added` (their
account hasn't added this chat), `not_allowed` (not in it, or may not post
now) or `unavailable` (removed). Sends, uploads and adds take the person's
session or their own API credential; bots, harnesses and internal callers
never send. An agent's program (an agent-signed token or a code-mode
request) sends only with `userConfirmation` quoting the user's approval, as
for email; otherwise the send answers 403 `confirmation_required`.

## Live updates

Writes that change what a page shows signal `external_chat_changed` in the
writing transaction: `{scope: "chats", account_id}` for an account's own chat
list, `{scope: "chat", chat_id}` for a chat. DSS coalesces a burst and pushes
a bare connection-gateway message `external_chat_changed` with
`{scope: "chats"}` to the account's owner or `{scope: "chat", chatId}` to
everyone who can view the chat; the page re-fetches.

## Notifications

A new live message (origin `remote` or `macro`, not a system line) signals
`external_chat_effects`; DSS drains the outbox and sends an
`external_chat_message` notification (`{provider, chatName, messageId}`,
body "New WhatsApp message", collapse key `external_chat:<id>`) to directly
shared users, team and channel members, and link viewers who have read the
chat, except the verified sender. History, system lines, replays, edits,
reactions and poll votes never notify. The message id is the notification id.

Released clients still name the pre-rename `WHATSAPP_GROUP` entity type and
`GraphqlWhatsappGroupMessageMetadata` in their GraphQL documents, so the
schema keeps both as inert stubs until 2026-11-30: the enum value is rejected
as input and the uninhabited type is never returned.

## Attachments

Bytes arrive in `external_chat_media_blob` (a provider download, or a file
staged for a send) and DSS stores them as a static file owned by the chat's
owner or the uploader, like Chat's media: anyone holding the file id can read
it, and unsharing doesn't take back an id already seen. A file no attachment
references any more is queued in `external_chat_file_deletion` by a trigger
and deleted from the static file service by DSS's drain.

## Code

`crates/comms/external_chat` is the provider-neutral domain: timeline and read
state, sharing, sends, uploads, attachment import, notification effects, the
`external_chat_changed`/`external_chat_effects` signals, the
`/external-chats` router and the Postgres adapters for the `external_chat*`
tables. It reaches a provider only through its `ChatProvider` port
(accounts, who can send, members and names, adding and detaching, the send
outbox); `ExternalChatService<P: ChatProvider>` is generic over it, and
`ChatProviders` sends every call to the provider its chat lives in. `crates/comms/whatsapp/whatsapp_linked` implements the port
(`WhatsAppProvider`) and keeps everything WhatsApp: pairing, the account's
chat list (with saved contacts) and phone-number lookups, rosters, ingest,
dispatch and the `/whatsapp` router; its ingest
writes the generic tables with `external_chat_outbound::pg` helpers.
`crates/comms/messenger_bot` implements it for bots (`BotChatProvider`).
Dependencies point from the providers to `external_chat`, never back.
DSS composes `ExternalChatService<ChatProviders>` in
`src/external_chat.rs`. The web app's conversation is
`features/external-chat`; the External tab lists every provider's chats
(`features/external-view`).

## Messenger bots

`crates/comms/messenger_bot` connects a bot its owner created at the messenger.
Official bot APIs give no access to a personal account, so Macro sees only the
chats the bot was added to, and everyone there sees messages sent from Macro
as the bot's.

- **On or off:** a deployment names the messengers it turns on; none by
  default ([runbook](../runbooks/messenger-bots.md)). There are adapters for
  Telegram, MAX, VK Teams, Bitrix24 and Lark.
- **Connecting:** `POST /messenger-bots/{provider}/connect` checks the entered
  values with the messenger, seals it (`messenger_bot_account`) and never
  returns it. One connected bot per person and messenger, and one owner per
  bot. An agent's program cannot connect.
- **Chats:** `messenger_bot_chat` lists the chats the bot's events named, by
  name only. The owner adds some of them; messages of the others are dropped,
  and an added chat starts empty.
- **Reading:** DSS replicas lease due accounts and read the messenger's events; a
  batch and the cursor after it are stored in one transaction under the lease.
- **Sending:** `messenger_bot_send` is the outbox. A chat's sends go in order;
  one is committed as `sending` before the request and becomes `unknown`, never
  resent, when no outcome is recorded. An account has at most a few sends in
  flight, so a slow server holds up only its own.
- **Another webhook in Bitrix24** registers another bot: chats of the earlier
  one stay readable and are added again to go on.
- **Disconnecting** deletes the sealed token, the names of chats never added
  and what waited to be sent; added chats stay readable. The token stays valid
  at the messenger until its owner revokes it there.

| | Telegram | MAX | VK Teams | Bitrix24 | Lark |
| --- | --- | --- | --- | --- | --- |
| The owner enters | the bot's token | the bot's token | the server's address and the bot's token | an inbound webhook with the `imbot` scope; Macro registers a bot there | id and secret of a custom app with a bot |
| Group messages it gets | with privacy mode (the default) only commands, replies and mentions; every one once it is off or the bot is an administrator | every one while the bot is an administrator, none otherwise | what the server delivers to the bot; not stated | every one (`supervisor` bot) | every one with the permission to read group messages |
| Direct chats | yes | yes | yes | yes | no: Lark does not list them; nor external groups |
| Before the chat was added | nothing | nothing | nothing | nothing | nothing: Lark has a history, Macro does not import it |
| Unread events are kept | 24 hours | for a time MAX does not state | not stated | 24 hours | read from the group's history |
| Edits, deletions made there | edits | both | both | both | neither |
| Text | 4096, 1024 under a file | 4000 | 800: Macro's limit, the text is part of the address | 20,000 | 20,000: Macro's limit for Lark's 150 KB |
| Files | received up to 20 MB | as attachments | yes | yes; not as an answer | up to 30 MB, images over 10 MB as files; no text under them, no stickers received |

Files are sent and received up to Macro's 32 MB where no smaller limit is named, in
the types every external chat allows (`SENDABLE_MEDIA`). MAX
calls long polling, which Macro uses, unsuitable for production and recommends
webhooks; a busy bot may lose events there.

## Follow-ups

- Soup and search registration; External, links and notifications are the
  entry points.
