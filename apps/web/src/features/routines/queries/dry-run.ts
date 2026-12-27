import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { fireAndForget } from '@core/util/fireAndForget';
import { type ObjectLike, throwOnErr } from '@core/util/result';
import { queryClient } from '@queries/client';
import { queryReadyGate } from '@queries/gate';
import { type MutationCallbacks, withCallbacks } from '@queries/utils';
import { queryOptions, useMutation, useQuery } from '@tanstack/solid-query';
import { type Accessor, createEffect, createMemo, on } from 'solid-js';
import { match } from 'ts-pattern';
import { z } from 'zod';
import { type DryRun, draftText } from '../core/dry-run';
import { scheduledActionKeys } from './keys';
import { invalidateSchedules } from './schedules';

/** How often a trial in progress is read again. */
const POLL_MS = 2_000;

const dryRunSchema = z.object({
  run_id: z.string(),
  status: z.string(),
  by_person: z.boolean(),
  current: z.boolean(),
  drafts: z.array(
    z.object({
      action_type: z.string().optional(),
      summary: z.string(),
      // A server from before them doesn't send them.
      details: z
        .object({
          special: z.string().optional(),
          tool: z.string().optional(),
          subject: z.string().optional(),
        })
        .optional(),
      recipients: z.array(z.string()),
      content: z.unknown().optional(),
    })
  ),
});

function toDryRun(sent: unknown): DryRun | null {
  if (sent === null) return null;
  const run = dryRunSchema.parse(sent);
  return {
    runId: run.run_id,
    state: match(run.status)
      .with('running', 'waiting_for_owner', () => 'running' as const)
      .with('completed', () => 'finished' as const)
      .otherwise(() => 'failed' as const),
    byPerson: run.by_person,
    current: run.current,
    drafts: run.drafts.map((draft) => {
      const { content } = draft;
      const text = draftText(content);
      return {
        type: draft.action_type,
        summary: draft.summary,
        about: draft.details,
        recipients: draft.recipients,
        text,
        details:
          text || content === undefined
            ? undefined
            : JSON.stringify(content, null, 2),
      };
    }),
  };
}

const url = (scheduleId: string) =>
  `${SERVER_HOSTS['scheduled-action']}/scheduled-actions/${scheduleId}/dry-run`;

// Cached past unmount; closes over the resolved schedule id only.
function dryRunQueryOptions(scheduleId: string, enabled: boolean) {
  return queryOptions({
    queryKey: scheduledActionKeys.dryRun({ scheduleId }).queryKey,
    enabled,
    queryFn: async ({ signal }) =>
      toDryRun(
        await throwOnErr(() =>
          fetchWithToken<ObjectLike | null>(url(scheduleId), {
            method: 'GET',
            signal,
          })
        )
      ),
    refetchOnMount: 'always',
    refetchOnWindowFocus: 'always',
    refetchInterval: ({ state }) =>
      state.data?.state === 'running' ? POLL_MS : false,
  });
}

/** A routine's latest trial, followed while it runs. */
export function useDryRunQuery(
  scheduleId: Accessor<string>,
  enabled: Accessor<boolean>
) {
  const query = useQuery(() => dryRunQueryOptions(scheduleId(), enabled()));
  const run = createMemo(() =>
    queryReadyGate(query) ? (query.data ?? undefined) : undefined
  );

  // One that ended well lets the routine be turned on.
  createEffect(
    on(
      () => run()?.state,
      (state, previous) => {
        if (previous === 'running' && state !== 'running')
          fireAndForget(invalidateSchedules(), 'routines');
      },
      { defer: true }
    )
  );
  return run;
}

export function useStartDryRunMutation(
  callbacks?: MutationCallbacks<unknown, Error, { scheduleId: string }>
) {
  return useMutation(() => ({
    mutationFn: async ({ scheduleId }: { scheduleId: string }) =>
      throwOnErr(() =>
        fetchWithToken<ObjectLike>(url(scheduleId), {
          method: 'POST',
        })
      ),
    ...withCallbacks<unknown, Error, { scheduleId: string }>(
      {
        onSettled: async (_started, _error, { scheduleId }) => {
          await Promise.all([
            queryClient.invalidateQueries({
              queryKey: scheduledActionKeys.dryRun({ scheduleId }).queryKey,
            }),
            invalidateSchedules(),
          ]);
        },
      },
      callbacks
    ),
  }));
}
