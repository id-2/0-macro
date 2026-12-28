# messenger_bot_outbound

Part of [`messenger_bot`](../AGENTS.md): `pg` (the `messenger_bot_*` tables and the
generic `external_chat*` ones), `kms` (token sealing), `http` and one module per
messenger.

- Telegram's token is part of its URL: errors drop the URL (`http::unanswered`), and a
  messenger's own error text is matched but never kept, logged or shown.
- An address a person entered (VK Teams, Bitrix24) or an answer named (files of MAX, VK
  Teams, Bitrix24) is requested only through `http::PublicWeb`: HTTPS, public hosts.
- Bitrix24 has no ready bot: `identify` registers one, always with the same code and
  token derived from the webhook, because registering again keeps the first token.
- Lark is read chat by chat; its cursor is a JSON object of milliseconds by group.
- Lock order: account, chat, child rows.
