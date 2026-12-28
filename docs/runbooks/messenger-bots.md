# Messenger bots

External chats of messengers people reach through a bot of their own. Off by
default: without the settings below `GET /messenger-bots` lists no messenger, the
app offers none, and the only background work ends sends that still wait.

## Turning a messenger on

document-storage-service reads both at startup (Doppler: `dev` and `prd`):

| Setting | Value |
| --- | --- |
| `MESSENGER_BOT_PROVIDERS` | Comma-separated names of the messengers to turn on: `telegram`, `max`, `vk_teams`, `bitrix24`, `lark`. |
| `MESSENGER_BOT_KMS_KEY_ID` | KMS key that seals bot tokens (encryption context: purpose `messenger-bot-token`, account id, provider). A symmetric key; an existing one may be shared, the purpose keeps ciphertexts apart. |
| `MAX_API_CA_CERTIFICATE` | Only with `max`: PEM of the root certificate, or the chain, that signs `platform-api2.max.ru`, from the Russian Ministry of Digital Development's official page. Trusted for MAX's requests only. |

A messenger without the key, or a name without an adapter, stops the service at
startup. The service needs `kms:Encrypt` and `kms:Decrypt` on the key.

No key of the messenger itself is needed: each person enters their own bot's.
Outbound HTTPS has to reach:

| Messenger | Host |
| --- | --- |
| Telegram | `api.telegram.org` |
| MAX | `platform-api2.max.ru`, and the upload and file hosts its answers name |
| VK Teams | the server each person enters, and its file host |
| Bitrix24 | the portal each person enters |
| Lark | `open.larksuite.com` |

VK Teams servers and Bitrix24 portals must have a public address: requests to private
networks are refused.

Turn the first one on only once every replica runs a release with messenger
bots, and do not roll back to an earlier one afterwards: that release cannot
read a chat of these messengers and fails the whole external chat list of its
owner and of everyone it is shared with. Detaching a chat or disconnecting the
bot does not help, their rows stay: going back needs a build of the earlier
release that skips these providers.

## Capacity

Each replica reads 256 bots at a time, for up to 50 seconds each, and opens
each token with KMS once a round. With more bots than readers, the others wait
for a turn: add replicas, or raise `READERS` in DSS's `messenger_bots.rs`. A
replica sends 16 messages at a time, four of them files, and per bot at most a few, one of them a file.

## Turning one off

Remove its name and restart. Reading and sending stop; added chats and their
messages stay readable, waiting sends expire after 10 minutes, and owners can still
disconnect their bots in the app. Telegram and Bitrix24 keep unread events for 24 hours, so
messages of a longer pause are lost; MAX and VK Teams do not say how long they do.

## Rotating the key

Tokens name the key that sealed them. Keep the old key enabled for decryption, or
have owners connect their bots again.

## When a bot does not work

`messenger_bot_account.last_error` holds a stable code, shown to the owner:

| Code | Meaning |
| --- | --- |
| `token_refused` | The messenger refused the token; it was deleted and the owner connects again. |
| `bot_in_use` | Another program reads this bot's events, or it has a webhook. |
| `rate_limited` | The messenger asked to wait. |
| `bot_not_allowed` | The bot lacks a permission, or the company restricts it. |
| `chat_not_found` | Every added chat refused to be read: the bot is no longer in it. |
| `messenger_refused` | A refusal without a known reason. |
| `messenger_unavailable` | No connection or no usable answer. |
| `internal_error` | Macro's own failure, such as KMS or the database; see the trace. |

Traces: `messenger_bot.poll`, `messenger_bot.dispatch` and `messenger_bot.import`, by
`account_id`, `send_id` or `chat_id`.
