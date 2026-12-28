import {
  type MyBot,
  myBots,
  myBotsState,
  myExternalAgents,
} from '@app/features/agents-view/core/my-bots';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { useChannelDirectory } from '@core/context/channels';
import { useAgentsQuery } from '@queries/agents/agents';
import {
  currentQueryAccount,
  isCurrentQueryAccount,
} from '@queries/auth/account-scope';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { getOrCreateDirectMessageChannel } from '@queries/channel/get-or-create-dm';
import { queryReadyGate } from '@queries/gate';
import { createMemo, onCleanup } from 'solid-js';
import { useDefaultBotQuery } from '../queries/default-bot';

/**
 * The viewer's personal bots, and their agents outside Rox. Someone without a
 * personal bot is given their first one here.
 */
export function useMyBots(setup: 'personal' | 'read-only' = 'personal') {
  const account = useQueryAccount();
  const userId = () => account()?.userId;
  const directory = useChannelDirectory();
  const agents = useAgentsQuery();
  const saved = createMemo(() => (queryReadyGate(agents) ? agents.data : []));
  const bots = createMemo(() => myBots(saved(), userId()));
  /** The chats already open with an agent, by bot id. */
  const chatIds = createMemo(
    () =>
      new Map(
        directory
          .channels()
          .flatMap((channel) =>
            channel.agentDm ? [[channel.agentDm.botId, channel.id]] : []
          )
      )
  );

  // A listed bot may still be waiting for its DM and pin after signup.
  // Set up once per sign-in, even for owners who already have personal bots.
  const defaultBot = useDefaultBotQuery(
    () => setup === 'personal' && queryReadyGate(agents),
    () => bots().length === 0 || bots().some((bot) => !chatIds().has(bot.id))
  );

  const state = () =>
    myBotsState({
      agents: agents.status,
      botCount: bots().length,
      defaultBot: {
        status: defaultBot.status,
        state: queryReadyGate(defaultBot) ? defaultBot.data.state : undefined,
      },
    });

  const retry = () =>
    agents.isError ? agents.refetch() : defaultBot.refetch();

  return {
    bots,
    externalAgents: createMemo(() => myExternalAgents(saved(), userId())),
    state,
    retry,
    chatId: (botId: string) => chatIds().get(botId),
  };
}

/**
 * Opens the viewer's chat with a bot through `show`. A bot without a chat yet
 * gets one first; only the bot asked for last is shown.
 */
export function useOpenBotChat(
  chatId: (botId: string) => string | undefined,
  show: (channelId: string) => void
) {
  let latestRequest = 0;
  onCleanup(() => latestRequest++);

  return async (bot: Pick<MyBot, 'id'>) => {
    const request = ++latestRequest;
    const account = currentQueryAccount();
    if (!account) return;
    const existing = chatId(bot.id);
    if (existing) {
      show(existing);
      return;
    }

    const created = await getOrCreateDirectMessageChannel(`bot|${bot.id}`);
    if (request !== latestRequest || !isCurrentQueryAccount(account)) return;
    if (created.isErr()) {
      toast.failure(t('myBots.openFailed'));
      return;
    }
    show(created.value);
  };
}
