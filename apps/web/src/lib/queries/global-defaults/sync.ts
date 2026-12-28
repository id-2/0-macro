import { setGlobalDefaults } from '@app/signal/global-defaults';
import { SERVER_HOSTS } from '@core/constant/servers';
import { useIsAuthenticated } from '@core/context/user';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { throwOnErr } from '@core/util/result';
import type { GlobalDefaults } from '@service-auth/generated/schemas/globalDefaults';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import { createEffect, on } from 'solid-js';
import { globalDefaultsKeys } from './keys';

const url = () => `${SERVER_HOSTS['auth-service']}/global-defaults`;

const FRESH_MS = 5 * 60 * 1000;

const globalDefaultsQueryOptions = (signedIn: boolean) =>
  queryOptions({
    queryKey: globalDefaultsKeys.current.queryKey,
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
  createEffect(
    on(
      () => (query.isSuccess ? query.data : undefined),
      (latest) => {
        if (latest) setGlobalDefaults(latest);
      }
    )
  );
}
