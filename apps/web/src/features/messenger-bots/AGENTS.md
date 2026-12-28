# Messenger bots

`/external/bot/:messenger`: connect a bot of your own at Telegram, MAX, VK
Teams, Bitrix24 or Lark, and add the chats it is in to Macro. Backed by DSS
`/messenger-bots`. Not here: the conversation (`features/external-chat`), the
External shell and sidebar (`features/external-view`), WhatsApp
(`features/whatsapp-linked`).

## Start here

- `core/messenger.ts`: connection states, setup steps, the facts read before
  connecting, and what each refusal code means.
- `messenger-page.tsx`: the page; `components/` its form and chat list.
- `@queries/messenger-bots`, `@service-storage/messenger-bots`: data layer.
- Copy lives in the `messengerBots` i18n namespace.

## Gotchas

- A failed read is `unknown`, a messenger missing from the answer is `off`.
  Neither is ever shown as "not connected".
- `botFacts` states what the adapter in `crates/comms/messenger_bot/outbound`
  does. Change both together; claim nothing the messenger's official docs or
  the adapter don't show.
- What a person enters is a credential: the form is `ph-no-capture`, secrets
  are dropped after each attempt, and nothing entered goes to telemetry.
- Disconnecting deletes the saved token in Macro only. The copy says the
  messenger keeps honoring it, since no bot API revokes it for us.

## Checks

From `apps/web`:

- `bunx vitest run --project app src/features/messenger-bots src/features/external-chat`
- `bun run test:functional -- 'messenger-bots.spec.ts$'`

Docs: `docs/architecture/external-chats.md`, `docs/agent-guide/external.md`.
