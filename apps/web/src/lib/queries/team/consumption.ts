import { throwOnErr } from '@core/util/result';
import { authServiceClient } from '@service-auth/client';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import { teamKeys } from './keys';

const STALE_MS = 5 * 60_000;

export type TeamConsumptionRequest = {
  teamId: string;
  /** Whole days in UTC as YYYY-MM-DD, both included. */
  from: string;
  to: string;
};

const teamConsumptionQueryOptions = (
  request: TeamConsumptionRequest | undefined
) =>
  queryOptions({
    queryKey: teamKeys.consumption(
      request?.teamId ?? '',
      request?.from ?? '',
      request?.to ?? ''
    ).queryKey,
    // Choosing another period stops the read of the one before.
    queryFn: ({ signal }) =>
      throwOnErr(() =>
        authServiceClient.getTeamConsumption(
          { from: request?.from ?? '', to: request?.to ?? '' },
          { signal }
        )
      ),
    enabled: request !== undefined,
    staleTime: STALE_MS,
    // Adding up a long period is heavy, and the person can try again.
    retry: false,
    throwOnError: false,
  });

/**
 * What each person on the viewer's current team consumed, for its owner.
 * `teamId` must be that team: the server answers for no other. Nothing is read
 * while the request is undefined.
 */
export function useTeamConsumptionQuery(
  request: Accessor<TeamConsumptionRequest | undefined>
) {
  return useQuery(() => teamConsumptionQueryOptions(request()));
}
