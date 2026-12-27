import type { SoupItemsQuery } from '@queries/soup/items';

type RecentListQuery = Pick<
  SoupItemsQuery,
  'fetchError' | 'error' | 'isPending' | 'isFetching' | 'hasPageData'
> & { readonly data: { entities: readonly unknown[] } | undefined };

/**
 * What Home says about the list its widgets share. `error` leaves out a network
 * failure while cached rows are on screen, so the failure is `fetchError`.
 */
export function recentListLabels(query: RecentListQuery): {
  sync: string;
  /** Why the widgets have no rows, until an answer says there are none. */
  pending?: string;
} {
  const failed = Boolean(query.fetchError ?? query.error);
  const busy = query.isPending || query.isFetching;
  // The list isn't readable while its first request is pending.
  const hasRows = !query.isPending && Boolean(query.data?.entities.length);
  const answered = !query.isPending && query.hasPageData;
  const settled = busy ? 'Обновление…' : 'Синхронизировано';
  const sync = failed ? 'Не удалось обновить' : settled;
  if (hasRows || answered) return { sync };
  return { sync, pending: failed ? 'Не удалось загрузить' : 'Загрузка…' };
}
