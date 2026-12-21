import { throwOnErr } from '@core/util/result';
import { createQueryKeys } from '@lukemorales/query-key-factory';
import { invalidateAgents } from '@queries/agents/agents';
import { dssFetch } from '@service-storage/client';
import type { DefaultBotStatus } from '@service-storage/generated/schemas/defaultBotStatus';
import { type Query, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';

/** How often a bot that is still being created is asked for again. */
const CREATING_POLL_MS = 3_000;

const defaultBotKeys = createQueryKeys('defaultBot', {
  status: (userId: string) => [userId],
});

/** Gives the viewer their first bot, or finishes giving it. Safe to repeat. */
async function ensureDefaultBot(): Promise<DefaultBotStatus> {
  const status = await throwOnErr(() =>
    dssFetch<DefaultBotStatus>('/bots/default', { method: 'POST' })
  );
  // The bot is in the agents list before the caller hears it is ready.
  await invalidateAgents();
  return status;
}

function pollWhileCreating(query: Query<DefaultBotStatus>) {
  return query.state.data?.state === 'creating' ? CREATING_POLL_MS : false;
}

function defaultBotQueryOptions(userId: string, enabled: boolean) {
  return {
    queryKey: defaultBotKeys.status(userId).queryKey,
    enabled: enabled && !!userId,
    queryFn: ensureDefaultBot,
    refetchInterval: pollWhileCreating,
    staleTime: Number.POSITIVE_INFINITY,
  };
}

/** Asks for the viewer's first bot while `enabled`: they have none. */
export function useDefaultBotQuery(
  userId: Accessor<string | undefined>,
  enabled: Accessor<boolean>
) {
  return useQuery(() => defaultBotQueryOptions(userId() ?? '', enabled()));
}
