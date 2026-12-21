import {
  type MyBot,
  myBots,
  myBotsState,
  myExternalAgents,
} from '@app/features/agents-view/core/my-bots';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { useChannelDirectory } from '@core/context/channels';
import { useUserId } from '@core/context/user';
import { useAgentsQuery } from '@queries/agents/agents';
import { getOrCreateDirectMessageChannel } from '@queries/channel/get-or-create-dm';
import { queryReadyGate } from '@queries/gate';
import { createMemo, onCleanup } from 'solid-js';
import { useDefaultBotQuery } from '../queries/default-bot';

/**
 * The viewer's personal bots, and their agents outside Rox. Someone without a
 * personal bot is given their first one here.
 */
export function useMyBots() {
  const userId = useUserId();
  const directory = useChannelDirectory();
  const agents = useAgentsQuery();
  const saved = createMemo(() => (queryReadyGate(agents) ? agents.data : []));
  const bots = createMemo(() => myBots(saved(), userId()));
  // Stays on once a bot was missing: the request also finishes the new bot's
  // chat after the bot itself is listed.
  const wasMissing = createMemo<boolean>(
    (missing) => missing || (queryReadyGate(agents) && bots().length === 0),
    false
  );
  const defaultBot = useDefaultBotQuery(userId, wasMissing);

  const state = () =>
    myBotsState({
      agents: agents.status,
      botCount: bots().length,
      defaultBot: {
        status: defaultBot.status,
        state: queryReadyGate(defaultBot) ? defaultBot.data.state : undefined,
      },
    });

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

  return async (bot: MyBot) => {
    const request = ++latestRequest;
    const existing = chatId(bot.id);
    if (existing) {
      show(existing);
      return;
    }

    const created = await getOrCreateDirectMessageChannel(`bot|${bot.id}`);
    if (request !== latestRequest) return;
    if (created.isErr()) {
      toast.failure(t('myBots.openFailed'));
      return;
    }
    show(created.value);
  };
}
