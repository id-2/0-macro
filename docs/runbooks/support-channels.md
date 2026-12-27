# Support channels

One channel per workspace, answered from a shared support account. Code:
`crates/comms/support_desk`; composition: `services/document_storage_service/src/support_desk.rs`.

Everything is off until it is configured. Shipping the code and its migration
(three new tables, nothing existing altered) changes nothing for users.

## Settings of document_storage_service

| Name | Meaning |
| --- | --- |
| `SUPPORT_USER_EMAIL` | The support account. It must already exist as a user. |
| `SUPPORT_OPERATOR_EMAILS` | Who answers as support, comma-separated. |
| `SUPPORT_CHANNELS_ENABLED` | `true` creates the channels. Off when unset. |
| `LAST_ONLINE_REDIS_URI` | The connection gateway's last-online store. Without it nobody is shown as online or offline. |

The first two go together; the service refuses to start with only one of them.

## Turn it on

1. Create the support account, with its display name and handle.
2. Set `SUPPORT_USER_EMAIL`, `SUPPORT_OPERATOR_EMAILS`, and
   `LAST_ONLINE_REDIS_URI`, then restart the service. Operators get an empty
   Support list; no channel exists yet.
3. Set `SUPPORT_CHANNELS_ENABLED=true` and restart. Within a minute every existing
   workspace has its channel, and a new workspace gets one within a minute.

Step 3 adds a channel to every workspace, so everyone sees it. It is the step to
confirm with the product owner.

## Turn it off

Unset `SUPPORT_CHANNELS_ENABLED` to stop creating channels and updating their
members. Existing channels and their history stay, and support can still answer.
Unset the operators and the account as well to close the operators' access; members
keep the channel as an ordinary one. No data is deleted either way.

## Look into it

- Spans: `support_desk.provision` (one per round) and, on the web,
  `support.send_reply` with `channel.id` and `message.id`.
- `support_channel` links a channel to `team.id`; `support_reply_author` says which
  operator wrote a reply. Members never see the latter.
- Someone who loses their connection can show as online for up to 150 seconds.
