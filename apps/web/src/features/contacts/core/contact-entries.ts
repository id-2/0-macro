import {
  emailFromContactUserId,
  normalizeContactPrincipal,
  type SearchedContactPerson,
} from '@app/lib/service-clients/service-contacts/client';

export const CONTACT_FILTERS = ['all', 'saved', 'team'] as const;

export type ContactFilter = (typeof CONTACT_FILTERS)[number];

/** The contacts service looks people up from this many characters. */
export const CONTACT_SEARCH_MIN_LENGTH = 2;

export type ContactEntry = {
  userId: string;
  email: string;
  displayName: string;
  /** The name came from a person or the server, not from the address. */
  isNamed: boolean;
  isSaved: boolean;
  isTeammate: boolean;
  isAgent: boolean;
};

export type ContactSources = {
  /** The viewer's saved contacts. */
  savedIds: readonly string[];
  /** Everyone on the viewer's team, whether saved or not. */
  teammateIds: Iterable<string>;
  /** What the server found for the current search. */
  people: readonly SearchedContactPerson[];
  /** Names the viewer gave when adding a contact, by user id. */
  names?: Readonly<Record<string, string>>;
  /** Addresses that are the viewer: nobody writes to themselves. */
  isViewer?: (userId: string) => boolean;
};

function nameFromEmail(email: string): string {
  const local = email.split('@')[0] ?? email;
  const words = local
    .split(/[._+-]+/)
    .filter(Boolean)
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1));
  return words.join(' ') || email;
}

/** One person per account, from saved contacts, the team and the search. */
export function buildContactEntries(sources: ContactSources): ContactEntry[] {
  const entries = new Map<string, ContactEntry>();

  const add = (
    rawId: string,
    facts: Partial<Pick<ContactEntry, 'isSaved' | 'isTeammate' | 'isAgent'>> & {
      name?: string | null;
    }
  ) => {
    const normalized = normalizeContactPrincipal(rawId);
    const userId = normalized?.userId ?? rawId.trim().toLowerCase();
    if (!userId || sources.isViewer?.(userId)) return;
    const email = normalized?.email ?? emailFromContactUserId(userId);
    const existing = entries.get(userId);
    const name =
      sources.names?.[userId]?.trim() ||
      facts.name?.trim() ||
      (existing?.isNamed ? existing.displayName : undefined);
    entries.set(userId, {
      userId,
      email,
      displayName: name || nameFromEmail(email),
      isNamed: Boolean(name),
      isSaved: Boolean(existing?.isSaved || facts.isSaved),
      isTeammate: Boolean(existing?.isTeammate || facts.isTeammate),
      isAgent: Boolean(existing?.isAgent || facts.isAgent),
    });
  };

  for (const id of sources.savedIds) add(id, { isSaved: true });
  for (const id of sources.teammateIds) add(id, { isTeammate: true });
  for (const person of sources.people) {
    add(person.userId, {
      name: person.name,
      isSaved: person.lists.includes('contacts'),
      isTeammate: person.isTeammate,
      isAgent: person.isAgent,
    });
  }

  return [...entries.values()].sort(
    (left, right) =>
      left.displayName.localeCompare(right.displayName) ||
      left.email.localeCompare(right.email)
  );
}

export function filterContactEntries(
  entries: readonly ContactEntry[],
  query: string,
  filter: ContactFilter
): ContactEntry[] {
  const needle = query.trim().toLowerCase();
  return entries.filter((entry) => {
    if (filter === 'saved' && !entry.isSaved) return false;
    if (filter === 'team' && !entry.isTeammate) return false;
    return (
      !needle ||
      entry.displayName.toLowerCase().includes(needle) ||
      entry.email.toLowerCase().includes(needle)
    );
  });
}
