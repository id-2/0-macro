import { modelLabel } from '@core/component/AI/constant/model-label';
import { agentSessionQueryOptions } from '@queries/agent-session/session';
import { useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { AgentConversationEntity } from '../core/recent-conversations';

/**
 * The readable model of a listed conversation. A chat's row carries it; a
 * session's does not, so it is read from the session itself once `seen`. It
 * shares the open session's cache entry and is not polled or read again by the
 * list. Undefined while unknown, and for a personal bot, whose model Rox picks.
 */
export function useConversationModel(
  conversation: Accessor<AgentConversationEntity>,
  seen: Accessor<boolean>
): Accessor<string | undefined> {
  const session = useQuery(() => ({
    ...agentSessionQueryOptions(conversation().id),
    enabled: seen() && conversation().type === 'agent_session',
    staleTime: Number.POSITIVE_INFINITY,
    refetchInterval: false as const,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
  }));
  return () => {
    const listed = conversation();
    const model =
      listed.type === 'agent_session'
        ? session.isSuccess
          ? session.data.model
          : undefined
        : listed.model;
    return model ? modelLabel(model) : undefined;
  };
}
