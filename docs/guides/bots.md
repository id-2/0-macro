# Building a bot

A bot is a Macro account for a program, such as a release job or a webhook
relay. It posts to channels under its own name. This guide creates one in the
app, then uses it from TypeScript with
[`@rox-one/sdk`](https://sdk.macro.com).

This is not about **My bots**, the assistants everyone has in Chat and Agents:
see [My bots](../agent-guide/ai-chat.md#my-bots) and, from code, [below](#my-bots-from-code).

## 1. Create the bot

Open **Settings → Developer → Bots** and click **Create bot**.

![The Bots settings page](images/bots/settings-bots.png)

Give the bot a name, and under **Channels** pick the channels it may post to.
Only private and team channels are listed. You can change them later from the
same page.

![The Create a bot form with one channel selected](images/bots/create-bot.png)

## 2. Copy the token

Click **Create bot**, then copy the **Bot token**. It starts with `mbot_` and
is shown only once, so put it in a secret store, not in code.

![The Bot created page with the token masked](images/bots/bot-token.png)

## 3. Send a message

A bot you create is personal, so it posts as itself on your behalf:
`requestedAs` names you, the owner, and the bot uses your access.

```ts
import { Macro } from '@rox-one/sdk';

const bot = new Macro({
  auth: { type: 'bot', token: process.env.ROX_BOT_TOKEN! },
});
const macro = bot.requestedAs(bot.users.byId('macro|you@example.com'));

await macro.channels.byId('<channel-id>').send('Deploy finished');
```

The channel id is the last part of the channel's URL. The message is posted by
the bot and shows who it was sent for:

![The message from Release bot in #releases](images/bots/bot-message.png)

## 4. Search

Bots can't search: search rejects bot tokens. Search with an API key from
**Settings → Developer → API Keys** instead. It acts as you.

```ts
import { Macro } from '@rox-one/sdk';

const macro = new Macro({ token: process.env.ROX_API_KEY! });

for await (const doc of macro.documents.search('roadmap', { pageSize: 5 })) {
  console.log(doc.id, await doc.name());
}
```

## Manage bots from code

An API key can do everything the settings page does: create and configure bots,
grant channels, read webhook URLs and mint or revoke tokens. An agent's program
(ExecuteCode, a routine) cannot mint a token or an API key, since the secret
would reach the model; it presents a `botCredential` card instead.

```ts
const macro = new Macro({ token: process.env.ROX_API_KEY! });

const bot = await macro.bots.create({ name: 'Release bot', handle: 'release-bot' });
await bot.grantChannel(macro.channels.byId('<channel-id>'));
const { secret } = await bot.createToken({ label: 'ci' });
const [webhook] = await bot.webhooks();
```

`secret` is shown only once. POST `{ "content": "..." }` to `webhook.url` with
the token in `x-macro-bot-token` and `x-macro-bot-scope: user`. Add
`"notification_policy": "Silent"` to post without notifying anyone; the SDK's
`channel.send(text, { silent: true })` does the same on any credential, and
`task.comment(text, { silent: true })` comments on a task, document, initiative
or CRM record without notifying anyone.

## My bots from code

"My bots" are the user's own agents, so the SDK reaches them as
`macro.agents`, not `macro.bots`. In `macro.agents.list()` they are the ones
with `personal`, and each comes with its pause, action modes, skills and waiting
proposals.

```ts
const bots = [];
for (const agent of await macro.agents.list()) {
  if (await agent.personal()) bots.push(agent);
}
const [bot] = bots;

await bot.actionModes(); // what it does on its own
await bot.memory(); // what it noted for itself
await bot.pause();
```

An agent's program (ExecuteCode, a routine) may read all of it and give a bot
less: pause it, turn a skill off, choose a stricter mode, take a site off its
browser's list. Anything that gives it more waits for the user:

- `agent.update(...)`, `agent.setSkill(skill, true)` and turning on one of its
  routines throw `RoxForbiddenError`. Nothing changed, and the message says that
  a proposal waits in the bot's chat. Tell the user; do not retry.
- `agent.resume()`, a freer action mode and higher caps are refused and leave no
  proposal: the user does them in the bot's profile.

With your API key you are the owner, except for action modes and browser sites:
a freer mode or another site needs you signed in to the app.

## What a bot can do

- **Personal bot** (the default): owned by you. It acts only as you, through
  `requestedAs`, and can read and post wherever you can.
- **Team bot**: turn on **Advanced → Mentionable** when creating it. Only team
  admins and owners can. Teammates can @mention it, and it can act as any
  team member.
- Messages are always credited to the bot, never to the user it acts for.
- No bot can search, whoever owns it.

## More

- [SDK documentation](https://sdk.macro.com): authentication, threads,
  mentions, edits and every other entity.
- [Bots settings walkthrough](../agent-guide/settings.md#bots) for driving the
  page in a browser.
- Example bots:
  [`anthropic-status-bot`](../../services/bots_service/anthropic-status-bot/README.md)
  (posts through the channel webhook without acting as anyone) and
  [`goalert-bot`](../../services/bots_service/goalert-bot/README.md) (threads, edits,
  acting as a user).
- Server code: [`crates/ai/cloud_agents/bots`](../../crates/ai/cloud_agents/bots/AGENTS.md). Who a bot may act
  as is decided in `crates/platform/auth/rox_authorization/core/src/bot_authorizer.rs`.
