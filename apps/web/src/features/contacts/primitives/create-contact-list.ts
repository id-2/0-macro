import { usePreference } from '@app/lib/preferences/use-preference';
import { useUserId } from '@core/context/user';
import { useIsConnectedSecondaryInbox } from '@core/user';
import { debouncedDependent } from '@core/util/debounce';
import { queryReadyGate } from '@queries/gate';
import { useCurrentTeamQuery } from '@queries/team/teams';
import { useQuery, useQueryClient } from '@tanstack/solid-query';
import { createMemo, createSignal } from 'solid-js';
import {
  buildContactEntries,
  CONTACT_SEARCH_MIN_LENGTH,
  type ContactFilter,
  filterContactEntries,
} from '../core/contact-entries';
import {
  addContactByEmail,
  contactSearchQueryOptions,
  savedContactsQueryOptions,
} from '../queries/contacts-source';

/** The viewer's contacts and teammates, searched, filtered and added to. */
export function createContactList() {
  const userId = useUserId();
  const isSecondaryInbox = useIsConnectedSecondaryInbox();
  const queryClient = useQueryClient();
  const [query, setQuery] = createSignal('');
  const [filter, setFilter] = createSignal<ContactFilter>('all');
  // The service keeps only the address, so a name given here stays on this device.
  const [names, setNames] = usePreference<Record<string, string>>(
    `macro:contacts:names:v1:${userId() ?? ''}`,
    { default: {} }
  );

  const settledQuery = debouncedDependent(() => query().trim(), 200);
  const saved = useQuery(() => savedContactsQueryOptions(userId()));
  const team = useCurrentTeamQuery();
  const search = useQuery(() =>
    contactSearchQueryOptions(userId(), settledQuery())
  );

  const entries = createMemo(() =>
    buildContactEntries({
      savedIds: queryReadyGate(saved) ? saved.data : [],
      teammateIds: queryReadyGate(team)
        ? (team.data?.members ?? []).map((member) => member.user_id)
        : [],
      people: queryReadyGate(search) ? search.data : [],
      names: names(),
      isViewer: (id) =>
        id === userId()?.toLowerCase() || Boolean(isSecondaryInbox(id)),
    })
  );
  const searches = () => query().trim().length >= CONTACT_SEARCH_MIN_LENGTH;

  return {
    query,
    setQuery,
    filter,
    setFilter,
    visible: createMemo(() =>
      filterContactEntries(entries(), query(), filter())
    ),
    /** Nobody is saved or on the team, whatever the filter and search. */
    isEmpty: () => entries().length === 0 && !query().trim(),
    isLoading: () => saved.isPending || team.isPending,
    /** The server is still answering the text in the field. */
    isSearching: () =>
      searches() && (settledQuery() !== query().trim() || search.isPending),
    searchFailed: () => searches() && search.isError,
    /** The list on screen misses saved contacts or teammates. */
    loadFailed: () => saved.isLoadingError || team.isLoadingError,
    retry: async () => {
      await Promise.all([
        saved.isError ? saved.refetch() : undefined,
        team.isError ? team.refetch() : undefined,
        searches() && search.isError ? search.refetch() : undefined,
      ]);
    },
    add: async (email: string, name = '') => {
      const added = await addContactByEmail(email);
      if (added.isErr()) return added;
      if (name.trim()) {
        setNames((current) => ({ ...current, [added.value]: name.trim() }));
      }
      const { queryKey } = savedContactsQueryOptions(userId());
      await queryClient.cancelQueries({ queryKey });
      queryClient.setQueryData(queryKey, (current) => [
        ...new Set([...(current ?? []), added.value]),
      ]);
      return added;
    },
  };
}

export type ContactList = ReturnType<typeof createContactList>;
