# support_desk

One support conversation per workspace. Read the `core/src/lib.rs` module doc
for the identity and access rules first. Layers: [`core`](core/AGENTS.md),
[`inbound`](inbound/AGENTS.md), [`outbound`](outbound/AGENTS.md).

## Checks

- `SQLX_OFFLINE=true cargo test -p support_desk_core -p support_desk_inbound`.
- `cargo test -p support_desk_outbound --features postgres` needs a live Postgres (`DATABASE_URL`).

## Gotchas

- Operators are never channel participants. Do not add them: about 70 readers
  of `comms_channel_participants` would show their personal account and open
  the workspace's channel to it.
- An operator reaches a channel only through `SupportDeskService::open`, which
  checks the operator list and the `support_channel` link. Mint the support
  user's access receipt from the id it returns, never from a raw path id.
- Creating channels is a separate switch, off by default. Reading and answering
  existing support channels does not need it.
- The channel is tied to `team.id`. Its name follows the team's handle or name
  and is refreshed by the reconciler, so never look a channel up by name.
