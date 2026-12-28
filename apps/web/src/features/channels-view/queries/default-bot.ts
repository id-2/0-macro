import { fireAndForget } from '@core/util/fireAndForget';
import { throwOnErr } from '@core/util/result';
import { createQueryKeys } from '@lukemorales/query-key-factory';
import { invalidateAgents } from '@queries/agents/agents';
import {
  assertQueryAccount,
  type QueryAccount,
} from '@queries/auth/account-scope';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { refreshChannelDirectory } from '@queries/channel/directory';
import { invalidateFavorites } from '@queries/favorites/favorites';
import { dssFetch } from '@service-storage/client';
import type { DefaultBotStatus } from '@service-storage/generated/schemas/defaultBotStatus';
import { type Query, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';

/** How often a bot that is still being created is asked for again. */
const CREATING_POLL_MS = 3_000;

const defaultBotKeys = createQueryKeys('defaultBot', {
  status: (userId: string, session: number) => [userId, session],
});

/** Gives the viewer their first bot, or finishes giving it. Safe to repeat. */
async function ensureDefaultBot(
  account: QueryAccount | undefined,
  missingChat: boolean
): Promise<DefaultBotStatus> {
  assertQueryAccount(account);
  const status = await throwOnErr(() =>
    dssFetch<DefaultBotStatus>('/bots/default', { method: 'POST' })
  );
  assertQueryAccount(account);
  // A ready reply can finish an earlier signup on another replica. The
  // response carries a bot id, never a channel id. Refresh the real pins.
  if (status.state === 'ready') {
    fireAndForget(
      Promise.all([
        invalidateFavorites(),
        // Avoid re-reading the whole directory for an established chat.
        missingChat
          ? refreshChannelDirectory([], { writer: account })
          : undefined,
      ]),
      'channels-view.default-bot'
    );
  }
  await invalidateAgents();
  assertQueryAccount(account);
  return status;
}

function pollWhileCreating(query: Query<DefaultBotStatus>) {
  return query.state.data?.state === 'creating' ? CREATING_POLL_MS : false;
}

function defaultBotQueryOptions(
  account: QueryAccount | undefined,
  enabled: boolean,
  missingChat: boolean
) {
  return {
    queryKey: defaultBotKeys.status(
      account?.userId ?? '',
      account?.session ?? -1
    ).queryKey,
    enabled: enabled && !!account,
    queryFn: () => ensureDefaultBot(account, missingChat),
    refetchInterval: pollWhileCreating,
    staleTime: Number.POSITIVE_INFINITY,
  };
}

/** A failed chat setup resumes on the next visit, including after sign-in. */
export function useDefaultBotQuery(
  enabled: Accessor<boolean>,
  missingChat: Accessor<boolean>
) {
  const account = useQueryAccount();
  return useQuery(() =>
    defaultBotQueryOptions(account(), enabled(), missingChat())
  );
}
