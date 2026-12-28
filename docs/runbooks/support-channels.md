# Support channels

Everyone always has one place to write to support: the channel of their workspace,
or, while they belong to none, a channel of their own. All of them are answered from
one support account. Code:
`crates/comms/support_desk`; composition: `services/document_storage_service/src/support_desk.rs`.

Everything is off until it is configured. Shipping the code and its migrations
(three new tables, nothing existing altered) changes nothing for users.

Agents, shared mailboxes, linked secondary profiles, unfinished registrations,
closed or disabled accounts, and the operators themselves get no channel of their
own. Someone who joins a workspace later keeps their own channel beside the
workspace's one.

## Settings of document_storage_service

| Name | Meaning |
| --- | --- |
| `SUPPORT_USER_EMAIL` | The support account. The service creates it when it is missing. |
| `SUPPORT_OPERATOR_EMAILS` | Who answers as support, comma-separated. |
| `SUPPORT_CHANNELS_ENABLED` | `true` creates the channels. Off when unset. |
| `LAST_ONLINE_REDIS_URI` | The connection gateway's last-online store. Without it nobody is shown as online or offline. |

The first two go together; the service refuses to start with only one of them.

## Turn it on

1. Check that no person already uses the support address: an account found under it
   becomes support as it is.
2. Set `SUPPORT_USER_EMAIL`, `SUPPORT_OPERATOR_EMAILS`, and
   `LAST_ONLINE_REDIS_URI`, then restart the service. Operators get an empty
   Support list; no channel exists yet.
3. Set `SUPPORT_CHANNELS_ENABLED=true` and restart. Within a minute the
   support account exists, and channels appear for workspaces and for people without
   one, 100 of each per minute. New ones get theirs within a minute.

Step 3 gives everyone a channel, so everyone sees it. It is the step to
confirm with the product owner.

The support account is only database rows. The identity provider does not know it,
so it has no password, no code, and nobody can sign in to it. Its address needs no
mailbox: operators read and answer in the app. Mail sent to the address is not
handled here.

On a release, make step 3 the last one, after the release is accepted. Servers from
before this feature show operators nothing, so after a rollback questions would wait
unseen.

## Turn it off

Unset `SUPPORT_CHANNELS_ENABLED` to stop creating channels and updating their
members. Existing channels and their history stay, and support can still answer.
Unset the operators and the account as well to close the operators' access; members
keep the channel as an ordinary one. No data is deleted either way.

## Look into it

- Spans: `support_desk.provision` (one per round) and, on the web,
  `support.send_reply` with `channel.id` and `message.id`.
- `support_channel` links a channel to `team.id` or to `"User".id`; `support_reply_author` says which
  operator wrote a reply. Members never see the latter.
- Someone who loses their connection can show as online for up to 150 seconds.
