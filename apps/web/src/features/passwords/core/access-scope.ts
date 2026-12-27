import type { PasswordItem } from './types';

/**
 * Who an item is open to: the whole team, only the recipients it was shared
 * with, or nobody besides its owner (and, in a team, the team's admins).
 */
export type AccessScope = 'team' | 'recipients' | 'private';

export function itemAccessScope(
  item: Pick<PasswordItem, 'shared' | 'sharedWithTeam'>
): AccessScope {
  if (item.sharedWithTeam) return 'team';
  return item.shared ? 'recipients' : 'private';
}

/** A personal vault never adds the team grant, whatever the draft asks for. */
export function draftAccessScope(
  draft: { private: boolean },
  personalVault: boolean
): AccessScope {
  return draft.private || personalVault ? 'private' : 'team';
}
