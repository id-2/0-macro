---
pr: 99
title: "fix(auth): stop making a support channel with fixed people at sign-up"
date: 2026-12-28
area: auth
crates:
  - authentication_service
  - rox_db_client
paths:
  - "services/authentication_service/src/api/webhooks/user/create_user_webhook.rs"
  - "services/authentication_service/src/service/provisioning.rs"
  - "crates/rox_db/rox_db_client/src/user/account.rs"
severity: user-facing
source: written
---

# Every new person got a channel with people who do not work here

## What broke

Sign-up made a private "Rox Support x ..." channel for each new person and added
16 fixed addresses to it: 15 first-party addresses and one agent. A welcome
message signed by one of them named two others as the company's heads. The list
came with the code from upstream and the rebrand only changed its domain, so
nobody who runs this product was in the channel, and questions asked there
reached no one.

The addresses belong to handles that any person can claim. Claiming one does not
open the channels: membership is by user id, and sign-up refuses first-party
addresses. But the first message a person writes in a channel is emailed to
members without an account. If the welcome message had failed to post, that first
message would go to all 15 mailboxes, including one a stranger had claimed.

Two places made the channel, the sign-up webhook and the provisioning worker, and
only the worker looked for an existing one, so a person could get two.

## Root cause

Who may read a customer's conversation was a constant in the code. No setting,
role or test tied it to the people who run the installation.

## Fix

- Sign-up and provisioning no longer make this channel or add anyone to one. The
  support channels feature replaces it once it is switched on.
- `starter_channel` is no longer one of an account's provisioning steps. One
  already queued is closed as `revoked` with `account_starter_channel_retired`,
  so it is neither retried nor shown as a delay. A finished one keeps its result.
- Teams keep their step. Starter documents, the default bot and the sign-up email
  sequence are unchanged.
- Channels that already exist, and their members, are not touched.

## Prior art

- `2026-12-09-pr415-pair-members-of-system-created-channels.md`: a copied staff
  list drifted; delete every consumer of the list.
- `2026-12-25-pr285-tie-admin-access-to-accounts.md`: whoever claims an address
  inherits what was granted to it.
- `2026-12-27-pr288-take-back-provisioning-work-a-stopped-server-left.md`: queued
  provisioning rows outlive the code that made them and have to be settled.

## Prevention

`a_queued_account_starter_channel_is_closed_without_making_a_channel` covers rows
left by an older version, and the activation tests assert that an account gets no
channel. Access to people's conversations has to come from roles or settings,
never from addresses in code.
