import {
  contactsClient,
  emailFromContactUserId,
  normalizeContactPrincipal,
  type SearchedContactPerson,
} from '@app/lib/service-clients/service-contacts/client';

export type ContactFilter = 'all' | 'saved' | 'team';

export interface ContactEntry {
  userId: string;
  email: string;
  displayName: string;
  isSaved: boolean;
  isTeammate: boolean;
  isAgent: boolean;
  lists: string[];
}

export interface ContactsClientLike {
  listContacts(signal?: AbortSignal): Promise<string[]>;
  searchContacts(
    query: string,
    limit?: number,
    signal?: AbortSignal
  ): Promise<SearchedContactPerson[]>;
  addContact(
    userId: string
  ): Promise<{ isOk(): boolean; error?: ReadonlyArray<{ message?: string }> }>;
}

export interface ContactsSource {
  listSaved(signal?: AbortSignal): Promise<string[]>;
  searchPeople(
    query: string,
    signal?: AbortSignal
  ): Promise<SearchedContactPerson[]>;
  addContact(
    rawInput: string,
    displayName?: string
  ): Promise<{ ok: true; entry: ContactEntry } | { ok: false; error: string }>;
}

function fallbackNameFromEmail(email: string): string {
  const local = email.split('@')[0] ?? email;
  const cleaned = local
    .split(/[._+-]+/)
    .filter(Boolean)
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join(' ');
  return cleaned || email;
}

/**
 * Merges saved contact principals (`GET /contacts`) with directory/search people
 * (`GET /contacts/search`) and any locally supplied display names.
 */
export function buildContactEntries(
  savedUserIds: readonly string[],
  searchedPeople: readonly SearchedContactPerson[],
  localNames?: ReadonlyMap<string, string>
): ContactEntry[] {
  const byKey = new Map<string, ContactEntry>();

  for (const rawId of savedUserIds) {
    const normalized = normalizeContactPrincipal(rawId);
    const userId = normalized?.userId ?? rawId.trim().toLowerCase();
    if (!userId) continue;
    const email = normalized?.email ?? emailFromContactUserId(userId);
    const customName = localNames?.get(userId)?.trim();
    byKey.set(userId, {
      userId,
      email,
      displayName: customName || fallbackNameFromEmail(email),
      isSaved: true,
      isTeammate: false,
      isAgent: false,
      lists: ['contacts'],
    });
  }

  for (const person of searchedPeople) {
    const normalized = normalizeContactPrincipal(person.userId);
    const userId = normalized?.userId ?? person.userId.trim().toLowerCase();
    if (!userId) continue;
    const email = normalized?.email ?? emailFromContactUserId(userId);
    const existing = byKey.get(userId);
    const customName =
      localNames?.get(userId)?.trim() || person.name?.trim() || undefined;
    const lists = Array.from(
      new Set([...(existing?.lists ?? []), ...(person.lists ?? [])])
    );
    const isSaved = Boolean(existing?.isSaved || lists.includes('contacts'));
    byKey.set(userId, {
      userId,
      email,
      displayName:
        customName || existing?.displayName || fallbackNameFromEmail(email),
      isSaved,
      isTeammate: Boolean(existing?.isTeammate || person.isTeammate),
      isAgent: Boolean(existing?.isAgent || person.isAgent),
      lists,
    });
  }

  return Array.from(byKey.values()).sort((left, right) => {
    const byName = left.displayName.localeCompare(right.displayName);
    return byName !== 0 ? byName : left.email.localeCompare(right.email);
  });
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
    if (!needle) return true;
    return (
      entry.displayName.toLowerCase().includes(needle) ||
      entry.email.toLowerCase().includes(needle) ||
      entry.userId.toLowerCase().includes(needle)
    );
  });
}

export function createContactsSource(
  client: ContactsClientLike = contactsClient
): ContactsSource {
  return {
    listSaved(signal?: AbortSignal) {
      return client.listContacts(signal);
    },
    searchPeople(query: string, signal?: AbortSignal) {
      return client.searchContacts(query, 50, signal);
    },
    async addContact(rawInput: string, displayName?: string) {
      const normalized = normalizeContactPrincipal(rawInput);
      if (!normalized) {
        return {
          ok: false,
          error: 'Enter a valid email address.',
        };
      }
      const result = await client.addContact(normalized.userId);
      if (!result.isOk()) {
        const detail = result.error?.[0]?.message;
        return {
          ok: false,
          error: detail || 'Unable to save contact right now.',
        };
      }
      const trimmedName = displayName?.trim();
      return {
        ok: true,
        entry: {
          userId: normalized.userId,
          email: normalized.email,
          displayName: trimmedName || fallbackNameFromEmail(normalized.email),
          isSaved: true,
          isTeammate: false,
          isAgent: false,
          lists: ['contacts'],
        },
      };
    },
  };
}
