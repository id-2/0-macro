# messenger_bot

External chats (`crates/comms/external_chat`) of the messengers whose official API
connects a bot, not a personal account: Telegram, MAX, VK Teams,
Bitrix24 and Lark. Its owner enters what the messenger asks for (a token, a webhook, an
app's id and secret), adds some of the bot's chats, and sends as the bot. `BotChatProvider` implements
`ChatProvider` for all of them; DSS composes it beside WhatsApp in `ChatProviders`
and runs the workers (`services/document_storage_service/src/messenger_bots.rs`).
Docs: `docs/architecture/external-chats.md`, turning it on:
`docs/runbooks/messenger-bots.md`. Layers: [`core`](core/AGENTS.md),
[`inbound`](inbound/AGENTS.md), [`outbound`](outbound/AGENTS.md).

## Checks

- `cargo test -p messenger_bot_core -p messenger_bot_outbound` with `SQLX_OFFLINE`
  unset and a migrated `DATABASE_URL`: `outbound/src/pg/test.rs` runs the use cases
  and workers over the real tables with a scripted messenger.

## Gotchas

- Read events by polling, never through a webhook, and never remove a webhook someone
  else set: a messenger gives each event to one reader.
- A cursor is passed to `poll` only after its batch is stored: reading on confirms, and
  for some messengers deletes, the events before it.
- `sending` is committed before the messenger is called. Only `BotError::RateLimited`
  and `Unreachable` (never connected) are sent again; everything unclear is `unknown`.
- Messages of chats nobody added are dropped in memory; only the chats' names are kept.
- A Telegram message id is only unique in its chat: source ids are `chat:message`.
- What Postgres can't store (NUL, an oversized id) is dropped by `storable` before the
  batch: one bad event would otherwise stop the account at the same cursor forever.
- One account may hold `ACCOUNT_SENDS` sends in flight, so a slow server entered by one
  person can't take every sender.
- With every messenger off the router and the expiry of sends still run: owners can
  disconnect, and nothing waits forever.
- Deleting our token does not revoke it: the app has to say so.

## Adding a messenger

1. An adapter in `outbound/src/<name>.rs` implementing `BotMessenger`, tested against
   `wiremock` with bodies from the official documentation.
   Addresses that people or answers name go through `http::PublicWeb`.
2. Its name in `setup` of DSS's `messenger_bots.rs`; its host in `service_urls`.
3. The web app's identity and connect fields for the provider.
