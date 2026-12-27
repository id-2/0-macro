import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { throwOnErr } from '@core/util/result';
import { createQueryKeys } from '@lukemorales/query-key-factory';
import { queryClient } from '@queries/client';
import type { SetTeamBotLimit } from '@service-auth/generated/schemas/setTeamBotLimit';
import type { TeamBotLimits } from '@service-auth/generated/schemas/teamBotLimits';
import { useMutation, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';

const keys = createQueryKeys('team-bot-limits', {
  /** The team is the caller's; its id keeps two accounts' reads apart. */
  of: (teamId: string) => ({ queryKey: [teamId] }),
});

const url = () => `${SERVER_HOSTS['auth-service']}/team/bot-limits`;

/** What the viewer's team lets its people's bots spend in a day, for its
 *  owner and admins. */
export function useTeamBotLimitsQuery(teamId: Accessor<string>) {
  return useQuery(() => ({
    queryKey: keys.of(teamId()).queryKey,
    queryFn: ({ signal }) =>
      throwOnErr(() =>
        fetchWithToken<TeamBotLimits>(url(), { method: 'GET', signal })
      ),
  }));
}

/** Sets the limit of a member, or without one of the whole team. */
export function useSetTeamBotLimit(teamId: Accessor<string>) {
  return useMutation(() => ({
    mutationFn: (size: SetTeamBotLimit) =>
      throwOnErr(() =>
        fetchWithToken<TeamBotLimits>(url(), {
          method: 'PUT',
          body: JSON.stringify(size),
        })
      ),
    onSuccess: (limits) =>
      queryClient.setQueryData(keys.of(teamId()).queryKey, limits),
  }));
}
