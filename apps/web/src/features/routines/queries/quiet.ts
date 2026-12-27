import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { type ObjectLike, throwOnErr } from '@core/util/result';
import { type MutationCallbacks, withCallbacks } from '@queries/utils';
import { useMutation } from '@tanstack/solid-query';
import { invalidateSchedules } from './schedules';

type SetQuiet = { scheduleId: string; quiet: boolean };

/** Whether a bot's routine tells its owner about runs that went well. */
export function useSetQuietMutation(
  callbacks?: MutationCallbacks<unknown, Error, SetQuiet>
) {
  return useMutation(() => ({
    mutationFn: async ({ scheduleId, quiet }: SetQuiet) =>
      throwOnErr(() =>
        fetchWithToken<ObjectLike>(
          `${SERVER_HOSTS['scheduled-action']}/scheduled-actions/${scheduleId}/preferences`,
          { method: 'PUT', body: JSON.stringify({ quiet }) }
        )
      ),
    ...withCallbacks<unknown, Error, SetQuiet>(
      { onSettled: invalidateSchedules },
      callbacks
    ),
  }));
}
