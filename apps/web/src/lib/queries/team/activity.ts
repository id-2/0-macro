import { throwOnErr } from '@core/util/result';
import { authServiceClient } from '@service-auth/client';
import { getTeamPresence } from '@service-connection/team-presence';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import { teamKeys } from './keys';

/** The gateway drops someone 150 seconds after their last ping. */
const PRESENCE_REFRESH_MS = 60_000;
const USAGE_STALE_MS = 5 * 60_000;

const teamPresenceQueryOptions = (teamId: string | undefined) =>
  queryOptions({
    queryKey: teamKeys.presence(teamId ?? '').queryKey,
    queryFn: () => throwOnErr(getTeamPresence),
    enabled: teamId !== undefined,
    staleTime: PRESENCE_REFRESH_MS / 2,
    refetchInterval: PRESENCE_REFRESH_MS,
    throwOnError: false,
  });

const teamUsageQueryOptions = (teamId: string | undefined) =>
  queryOptions({
    queryKey: teamKeys.usage(teamId ?? '').queryKey,
    queryFn: () => throwOnErr(() => authServiceClient.getTeamUsage()),
    enabled: teamId !== undefined,
    staleTime: USAGE_STALE_MS,
    // A read that ran out of time would only run out of it again.
    retry: false,
    throwOnError: false,
  });

/**
 * Who on the viewer's current team is online. `teamId` must be that team: the
 * server answers for no other.
 */
export function useTeamPresenceQuery(teamId: Accessor<string | undefined>) {
  return useQuery(() => teamPresenceQueryOptions(teamId()));
}

/**
 * What the viewer's current team used in the last 30 days. Admins and the
 * owner get everyone, other members only themselves.
 */
export function useTeamUsageQuery(teamId: Accessor<string | undefined>) {
  return useQuery(() => teamUsageQueryOptions(teamId()));
}
