import { useGlobalNotificationSource } from '@components/app/GlobalAppState';
import { useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { queryReadyGate } from '@queries/gate';
import {
  invalidateSupport,
  supportChannelsQueryOptions,
  supportViewerQueryOptions,
} from '@queries/support/support';
import { useQuery, useQueryClient } from '@tanstack/solid-query';
import { type Accessor, createEffect, on } from 'solid-js';

/** What the support desk is for the viewer; undefined until known. */
export function useSupportViewer() {
  const userId = useUserId();
  const viewer = useQuery(() => supportViewerQueryOptions(userId()));
  return () => (queryReadyGate(viewer) ? viewer.data : undefined);
}

/** Every workspace's support channel, for operators; idle for anyone else. */
export function useSupportChannels() {
  const userId = useUserId();
  const viewer = useSupportViewer();
  const query = useQuery(() =>
    supportChannelsQueryOptions(userId(), viewer()?.isOperator === true)
  );
  return {
    channels: () => (queryReadyGate(query) ? query.data : undefined),
    failed: () => query.isError && query.data === undefined,
    retry: () => query.refetch(),
  };
}

/**
 * The support channel an operator answers in under this id. In their own
 * workspace's channel an operator is a member too, so there `asSupport`
 * decides which of the two views opens.
 */
export function useOperatorChannel(
  channelId: Accessor<string | undefined>,
  asSupport: Accessor<boolean> = () => false
) {
  const viewer = useSupportViewer();
  const { channels } = useSupportChannels();
  return () => {
    const id = channelId();
    if (!id || (viewer()?.channelId === id && !asSupport())) return undefined;
    return channels()?.find((channel) => channel.channelId === id);
  };
}

/** Refresh what an operator sees as soon as a notification arrives. */
export function useSupportLiveUpdates(
  channelId: Accessor<string | undefined> = () => undefined
) {
  const userId = useUserId();
  const queryClient = useQueryClient();
  const source = useGlobalNotificationSource();
  createEffect(
    on(
      () => source.notifications()[0]?.id,
      () => {
        const user = userId();
        if (user)
          fireAndForget(
            invalidateSupport(queryClient, user, channelId()),
            'support-desk'
          );
      },
      { defer: true }
    )
  );
}
