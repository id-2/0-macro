import type { Favorite } from '@service-storage/generated/schemas/favorite';
import { createMemo } from 'solid-js';
import { useFavoritesQuery } from './favorites';

/** Whether Drive lists a favorite: its folders, databases, forms and files. */
export function isDrivePin(
  favorite: Pick<Favorite, 'entityType' | 'documentSubType'>
): boolean {
  return (
    favorite.entityType === 'project' ||
    favorite.entityType === 'database' ||
    favorite.entityType === 'form' ||
    (favorite.entityType === 'document' && favorite.documentSubType !== 'task')
  );
}

/** What the viewer pinned in Drive, in their own order. */
export function useDrivePins() {
  const query = useFavoritesQuery();
  const pins = createMemo(() =>
    (query.data?.favorites ?? [])
      .filter(isDrivePin)
      .sort((a, b) => a.sortOrder - b.sortOrder)
  );
  return {
    pins,
    loading: () => query.isPending && !query.data,
    failed: () => query.isError && !query.data,
    retry: async () => {
      await query.refetch({ requestPolicy: 'network-only' });
    },
  };
}
