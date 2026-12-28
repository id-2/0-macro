import { externalChatApi } from '@app/features/external-chat/queries/production-api';
import { connectionState } from '@app/features/external-view/core/connection-state';
import { decodeAccount } from '@app/features/whatsapp-linked/queries/decode';
import { fireAndForget } from '@core/util/fireAndForget';
import { useExternalChatsQuery } from '@queries/external-chats';
import { queryReadyGate } from '@queries/gate';
import { useWhatsappLinkedAccountQuery } from '@queries/whatsapp-linked';
import { createMemo } from 'solid-js';
import { match } from 'ts-pattern';
import type { BriefContext } from '../context/brief-context';
import type { BriefSection, BriefSourceStatus } from '../core/brief';
import { failedStatus } from './access-refusal';

/** Chats of the messengers the person connected. */
export function useExternalSection(context: BriefContext): BriefSection {
  const query = useExternalChatsQuery(
    externalChatApi,
    () => context.userId() ?? ''
  );
  const chats = () => (queryReadyGate(query) ? query.data : undefined);
  const items = createMemo(() =>
    (chats() ?? [])
      .filter((chat) => chat.unreadCount > 0)
      .map((chat) => ({
        id: `external:${chat.id}`,
        source: 'external' as const,
        title: chat.name,
        reason: {
          kind:
            chat.kind === 'direct'
              ? ('direct_message' as const)
              : ('unread' as const),
        },
        open: () => context.openExternalChat(chat.id),
      }))
  );
  // Without chats only the account says whether there is one to read.
  const account = useWhatsappLinkedAccountQuery(() => context.userId() ?? '');
  const withoutChats = (): BriefSourceStatus =>
    match(
      connectionState({
        isPending: account.isPending,
        account: queryReadyGate(account)
          ? decodeAccount(account.data.account)
          : undefined,
      })
    )
      .with('checking', () => 'loading' as const)
      .with('unknown', () => failedStatus(account.error))
      .with('connected', () => 'ready' as const)
      .with('not-connected', 'signed-out', () => 'not_connected' as const)
      .exhaustive((): BriefSourceStatus => 'error');
  return {
    source: 'external',
    get status() {
      const known = chats();
      if (known) return known.length > 0 ? 'ready' : withoutChats();
      return query.isError ? failedStatus(query.error) : 'loading';
    },
    get items() {
      return items();
    },
    hasMore: false,
    get fetching() {
      return query.isFetching || account.isFetching;
    },
    get stale() {
      return chats() !== undefined && query.isError;
    },
    retry: () => {
      fireAndForget(query.refetch(), 'daily-brief');
      if (account.isError) fireAndForget(account.refetch(), 'daily-brief');
    },
  };
}
