import { setGlobalDefaults } from '@app/signal/global-defaults';
import { SERVER_HOSTS } from '@core/constant/servers';
import { useIsAuthenticated } from '@core/context/user';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { throwOnErr } from '@core/util/result';
import { createQueryKeys } from '@lukemorales/query-key-factory';
import type { GlobalDefaults } from '@service-auth/generated/schemas/globalDefaults';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import { createEffect } from 'solid-js';

const keys = createQueryKeys('global-defaults', { current: null });

const url = () => `${SERVER_HOSTS['auth-service']}/global-defaults`;

const FRESH_MS = 5 * 60 * 1000;

const globalDefaultsQueryOptions = (signedIn: boolean) =>
  queryOptions({
    queryKey: keys.current.queryKey,
    enabled: signedIn,
    staleTime: FRESH_MS,
    queryFn: ({ signal }) =>
      throwOnErr(() =>
        fetchWithToken<GlobalDefaults>(url(), { method: 'GET', signal })
      ),
  });

/**
 * Keeps the platform owner's settings current while someone is signed in. A
 * failed read leaves the last known ones in place. Call once, from the root.
 */
export function useSyncGlobalDefaults(): void {
  const signedIn = useIsAuthenticated();
  const query = useQuery(() => globalDefaultsQueryOptions(!!signedIn()));
  // The settings outlive the query: they are stored for the next launch.
  createEffect(() => {
    if (query.isSuccess) setGlobalDefaults(query.data);
  });
}
