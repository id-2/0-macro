import type {
  SoupEntityIdentity,
  SoupRow,
} from '@app/features/soup/collection/types';

/**
 * How many tasks the list's filters leave. A group's header knows its full
 * size before its tasks load, so those add up; tasks that can sit in several
 * groups (one per assignee) are counted once instead, as far as they loaded.
 */
export function taskResultCount(
  rows: readonly SoupRow<SoupEntityIdentity>[],
  options: { repeats: boolean; hasMore: boolean }
): { value: number; hasMore: boolean } {
  const groups = rows.flatMap((row) =>
    row.kind === 'group-header' ? [row.count] : []
  );
  const sizes = groups.filter((count) => count !== undefined);
  if (!options.repeats && groups.length > 0 && sizes.length === groups.length) {
    return {
      value: sizes.reduce((total, count) => total + count, 0),
      hasMore: false,
    };
  }
  const ids = new Set(
    rows.flatMap((row) => (row.kind === 'entity' ? [row.entity.id] : []))
  );
  return {
    value: ids.size,
    hasMore: options.hasMore || rows.some((row) => row.kind === 'load-more'),
  };
}
