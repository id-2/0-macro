import { throwOnErr } from '@core/util/result';
import { storageServiceClient } from '@service-storage/client';
import type { MessageCursor } from '@service-storage/messages';
import {
  infiniteQueryOptions,
  type QueryClient,
  queryOptions,
} from '@tanstack/solid-query';
import { supportKeys } from './keys';

const LIST_REFRESH_MS = 20_000;
const TIMELINE_REFRESH_MS = 8_000;
/** Clients report themselves about once a minute. */
const PRESENCE_REFRESH_MS = 45_000;

const client = storageServiceClient.support;

export function supportViewerQueryOptions(userId: string | undefined) {
  return queryOptions({
    queryKey: supportKeys.viewer(userId ?? '').queryKey,
    queryFn: () => throwOnErr(() => client.viewer()),
    enabled: Boolean(userId),
    staleTime: 5 * 60_000,
  });
}

export function supportChannelsQueryOptions(
  userId: string | undefined,
  isOperator: boolean
) {
  return queryOptions({
    queryKey: supportKeys.channels(userId ?? '').queryKey,
    queryFn: () => throwOnErr(() => client.channels()),
    enabled: Boolean(userId) && isOperator,
    refetchInterval: LIST_REFRESH_MS,
    refetchOnWindowFocus: true,
  });
}

export function supportParticipantsQueryOptions(
  userId: string | undefined,
  channelId: string
) {
  return queryOptions({
    queryKey: supportKeys.participants(userId ?? '', channelId).queryKey,
    queryFn: () => throwOnErr(() => client.participants(channelId)),
    enabled: Boolean(userId),
    refetchInterval: PRESENCE_REFRESH_MS,
    refetchOnWindowFocus: true,
  });
}

export function supportTimelineQueryOptions(
  userId: string | undefined,
  channelId: string
) {
  return infiniteQueryOptions({
    queryKey: supportKeys.timeline(userId ?? '', channelId).queryKey,
    queryFn: ({ pageParam }) =>
      throwOnErr(() => client.timeline(channelId, pageParam)),
    initialPageParam: undefined as MessageCursor | undefined,
    getNextPageParam: (page) => page.next_cursor ?? undefined,
    enabled: Boolean(userId),
    refetchInterval: TIMELINE_REFRESH_MS,
    refetchOnWindowFocus: true,
  });
}

export function supportThreadQueryOptions(
  userId: string | undefined,
  channelId: string,
  rootId: string | undefined
) {
  return queryOptions({
    queryKey: supportKeys.thread(userId ?? '', channelId, rootId ?? '')
      .queryKey,
    queryFn: () => throwOnErr(() => client.thread(channelId, rootId ?? '')),
    enabled: Boolean(userId && rootId),
    refetchInterval: TIMELINE_REFRESH_MS,
  });
}

/** Refresh the operator's list and one conversation, or all that are open. */
export function invalidateSupport(
  queryClient: QueryClient,
  userId: string,
  channelId?: string
) {
  return Promise.all([
    queryClient.invalidateQueries({
      queryKey: supportKeys.channels(userId).queryKey,
    }),
    ...(channelId
      ? [
          queryClient.invalidateQueries({
            queryKey: supportKeys.timeline(userId, channelId).queryKey,
          }),
          queryClient.invalidateQueries({
            queryKey: [...supportKeys.thread._def, userId, channelId],
          }),
        ]
      : []),
  ]);
}

export function sendSupportReply(
  ...args: Parameters<typeof client.reply>
): ReturnType<typeof client.reply> {
  return client.reply(...args);
}

export function markSupportChannelRead(channelId: string) {
  return throwOnErr(() => client.markRead(channelId));
}
