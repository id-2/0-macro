# Support desk

One support channel per workspace, seen from two sides. Members use the ordinary
channel; operators (people who answer as support) open the same channel through
`/support`, without being in it. Server: `crates/comms/support_desk`.

- `primitives/support-access.ts`: who the viewer is (`useSupportViewer`), the
  operator's channels, and `useOperatorChannel`, which decides whether a channel
  id opens the operator's view.
- `views/support-channel-list.tsx`, `views/support-conversation.tsx`: the
  operator's side, mounted by Chat and by the channel block.
- `views/support-people.tsx`: who is connected; also above the member's channel.
- `primitives/create-support-outbox.ts`: replies on their way.

## Gotchas

- An operator is not a participant: ordinary channel reads and writes are refused
  for them. Never open their channel through `features/channel` hooks.
- In their own workspace an operator is a member too. There the channel opens as
  the member's unless Chat's list is on support.
- A retry must send the same message id: the server answers a repeated id with the
  message it already stored, so nothing is posted twice.
- `online` is `null` when the server doesn't know. Show nothing then, not offline.
