import type { PasswordFilter } from './types';

/**
 * Why the list shows nothing. `vault` is the only one that says there are no
 * items at all; every other reason names what narrows the list.
 */
export type VaultEmptyReason =
  | 'vault'
  | 'search'
  | 'kinds'
  | 'folder'
  | 'favorites'
  | 'recent'
  | 'shared';

export function vaultEmptyReason(list: {
  search: string;
  filter: PasswordFilter;
  /** Types chosen in the type filter. */
  kindCount: number;
  /** Items in the whole vault, before any filter. */
  itemCount: number;
}): VaultEmptyReason {
  if (list.search.trim()) return 'search';
  if (list.filter === 'all' && list.itemCount === 0) return 'vault';
  if (list.kindCount > 0) return 'kinds';
  if (
    list.filter === 'favorites' ||
    list.filter === 'recent' ||
    list.filter === 'shared'
  )
    return list.filter;
  return list.filter === 'all' ? 'vault' : 'folder';
}
