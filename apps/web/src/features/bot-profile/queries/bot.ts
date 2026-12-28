import { invalidateBots } from '@app/features/extensions/queries/bot-cache';
import { useUserId } from '@core/context/user';
import {
  type AgentWithHarnessId,
  invalidateAgents,
  useAgentsQuery,
} from '@queries/agents/agents';
import { useUploadAgentAvatarMutation } from '@queries/agents/avatar';
import { agentKeys } from '@queries/agents/keys';
import { botKeys, botProfileKeys } from '@queries/bots/keys';
import { channelKeys } from '@queries/channel/keys';
import { queryClient } from '@queries/client';
import { queryReadyGate } from '@queries/gate';
import { agentRefusalCode, HANDLE_RESERVED } from '@service-storage/client';
import type { Bot } from '@service-storage/generated/schemas/bot';
import type { PatchAgentRequest } from '@service-storage/generated/schemas/patchAgentRequest';
import type { PatchBotRequest } from '@service-storage/generated/schemas/patchBotRequest';
import { type Accessor, createMemo } from 'solid-js';
import type { BotSource, Outcome } from '../context/bot-profile-context';
import { findProfileBot, type ProfileBot } from '../core/profile-bot';
import { outcomeOf, readOf, send } from './http';

const HOST = 'document-storage-service';

/** Puts a saved bot into the list the whole app reads. */
function patchCachedAgent(
  botId: string,
  patch: (agent: AgentWithHarnessId) => AgentWithHarnessId
) {
  queryClient.setQueryData<AgentWithHarnessId[]>(
    agentKeys.list.queryKey,
    (agents) =>
      agents?.map((agent) => (agent.bot.id === botId ? patch(agent) : agent))
  );
}

/** Reads a bot's name and picture again wherever they show. */
function invalidateBot(botId: string) {
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: botKeys.list.queryKey }),
    queryClient.invalidateQueries({
      queryKey: botProfileKeys.detail(botId).queryKey,
    }),
    queryClient.invalidateQueries({ queryKey: channelKeys.channelBots._def }),
  ]);
}

async function patchAgent(
  botId: string,
  change: PatchAgentRequest
): Promise<Outcome> {
  const saved = await send<AgentWithHarnessId>(
    HOST,
    'PATCH',
    `/agents/${botId}`,
    change
  );
  if (saved.ok) {
    patchCachedAgent(botId, () => saved.data);
    await invalidateBot(botId);
  }
  return outcomeOf(saved);
}

async function patchIdentity(
  botId: string,
  change: PatchBotRequest
): Promise<Outcome> {
  const saved = await send<Bot>(HOST, 'PATCH', `/bots/${botId}`, change);
  if (saved.ok) {
    patchCachedAgent(botId, (agent) => ({ ...agent, bot: saved.data }));
    await invalidateBot(botId);
    return { ok: true };
  }
  return {
    ...saved,
    handleReserved:
      agentRefusalCode(saved.status, { message: saved.message }) ===
      HANDLE_RESERVED,
  };
}

/** Pausing, resuming and deleting can be done and still answer 503 for what is
 *  left to do, so the bot is read again whatever the answer. */
async function changeLifecycle(
  botId: string,
  method: 'POST' | 'DELETE',
  path: string
): Promise<Outcome> {
  const changed = await send(HOST, method, path);
  await Promise.all([
    method === 'DELETE' ? invalidateBots() : invalidateAgents(),
    invalidateBot(botId),
  ]);
  return outcomeOf(changed);
}

/** The viewer's personal bot with this id; undefined for any other agent, and
 *  while the bots aren't read yet. */
export function useOwnPersonalBot(
  botId: Accessor<string | undefined>
): Accessor<ProfileBot | undefined> {
  const userId = useUserId();
  const agents = useAgentsQuery();
  return createMemo(() => {
    const id = botId();
    if (!id || !queryReadyGate(agents)) return undefined;
    return findProfileBot(agents.data, userId(), id);
  });
}

export function useBotSource(botId: Accessor<string>): BotSource {
  const userId = useUserId();
  const agents = useAgentsQuery();
  const upload = useUploadAgentAvatarMutation();

  return {
    bot: readOf(agents, (saved) => ({
      bot: findProfileBot(saved, userId(), botId()),
    })),
    saveIdentity: ({ name, handle, avatarUrl }) =>
      patchIdentity(botId(), { name, handle, avatar_url: avatarUrl }),
    saveInstructions: (instructions) => patchAgent(botId(), { instructions }),
    saveApps: (mcp) => patchAgent(botId(), { mcp }),
    saveReach: ({ scope, channelIds }) =>
      patchAgent(botId(), {
        channels: {
          channel_scope: scope,
          channel_ids: scope === 'all' ? [] : channelIds,
        },
      }),
    pause: () => changeLifecycle(botId(), 'POST', `/bots/${botId()}/pause`),
    resume: () => changeLifecycle(botId(), 'POST', `/bots/${botId()}/resume`),
    remove: () => changeLifecycle(botId(), 'DELETE', `/bots/${botId()}`),
    uploadPicture: (file) => upload.mutateAsync(file),
  };
}
