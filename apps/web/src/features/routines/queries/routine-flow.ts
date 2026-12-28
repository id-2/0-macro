import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { fireAndForget } from '@core/util/fireAndForget';
import { type ObjectLike, throwOnErr } from '@core/util/result';
import { queryClient } from '@queries/client';
import { z } from 'zod';
import { scheduledActionKeys } from './keys';
import { invalidateSchedules } from './schedules';

const revision = z.number().int().nonnegative();
const position = z.number().min(-1_000_000).max(1_000_000);
const binding = z
  .object({
    scheduleId: z.string().uuid(),
    revision,
    layoutRevision: revision,
    nodeIds: z.array(z.string().uuid()).min(1).max(40),
    stepKinds: z.array(z.enum(['agent', 'code'])),
    positions: z
      .array(z.object({ nodeId: z.string().uuid(), x: position, y: position }))
      .max(40),
  })
  .refine((data) => {
    const ids = new Set(data.nodeIds);
    return (
      data.stepKinds.length === ids.size &&
      ids.size === data.nodeIds.length &&
      data.positions.every((p) => ids.has(p.nodeId)) &&
      new Set(data.positions.map((p) => p.nodeId)).size ===
        data.positions.length
    );
  });
export type BoundFlow = z.infer<typeof binding>;

const receipt = z.object({
  runId: z.string().uuid(),
  revision,
  mode: z.literal('dry_run'),
});
const trial = receipt.extend({
  status: z.enum([
    'running',
    'waiting_for_owner',
    'completed',
    'failed',
    'cancelled',
    'limit_reached',
    'expired',
    'skipped',
  ]),
  startedAt: z.string(),
  finishedAt: z.string().nullish(),
  claimExpired: z.boolean().optional(),
  drafts: z.array(z.object({ summary: z.string() })),
});
const usage = z.array(
  z.object({
    runId: z.string(),
    partial: z.boolean(),
    total: z.object({
      calls: revision,
      unpricedCalls: revision,
      costMicros: revision.nullish(),
    }),
  })
);
export type FlowTrial = z.infer<typeof trial>;

async function request(
  scheduleId: string,
  path: string,
  method: 'GET' | 'PUT' | 'POST',
  body?: object,
  signal?: AbortSignal
) {
  const url = `${SERVER_HOSTS['scheduled-action']}/scheduled-actions/${encodeURIComponent(scheduleId)}/${path}`;
  return throwOnErr(() =>
    fetchWithToken<ObjectLike | null>(url, {
      method,
      personalSession: path.startsWith('trials'),
      signal,
      ...(body
        ? {
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(body),
          }
        : {}),
    })
  );
}

function readBinding(raw: unknown, id: string, expected?: number) {
  const data = binding.parse(raw);
  if (
    data.scheduleId !== id ||
    (expected !== undefined && data.revision !== expected)
  )
    throw Error('flow_revision_mismatch');
  return data;
}
function versions(flow: BoundFlow) {
  return {
    expectedRevision: flow.revision,
    expectedLayoutRevision: flow.layoutRevision,
  };
}

// A receipt can outlive the board that issued the request. Keep the existing
// list, activation UI and dry-run panel in sync even after switching tabs.
function invalidateTrial(scheduleId: string) {
  const keys = [
    scheduledActionKeys.list,
    scheduledActionKeys.detail({ scheduleId }),
    scheduledActionKeys.dryRun({ scheduleId }),
  ];
  fireAndForget(
    Promise.all(
      keys.map(({ queryKey }) => queryClient.invalidateQueries({ queryKey }))
    ).then(() => undefined),
    'routines'
  );
}

// All writes are conditional. The order endpoint receives no source or configuration.
export const routineFlowApi = {
  invalidateTrial,
  async load(id: string, rev?: number, signal?: AbortSignal) {
    return readBinding(
      await request(
        id,
        rev === undefined ? 'flow' : `flow?revision=${rev}`,
        'GET',
        undefined,
        signal
      ),
      id,
      rev
    );
  },
  async position(flow: BoundFlow, positions: BoundFlow['positions']) {
    const saved = readBinding(
      await request(flow.scheduleId, 'flow', 'PUT', {
        ...versions(flow),
        positions,
      }),
      flow.scheduleId,
      flow.revision
    );
    if (saved.nodeIds.join() !== flow.nodeIds.join())
      throw Error('flow_identity_mismatch');
    return saved;
  },
  async reorder(flow: BoundFlow, nodeIds: readonly string[]) {
    if (
      nodeIds.length !== flow.nodeIds.length ||
      new Set(nodeIds).size !== nodeIds.length ||
      nodeIds.some((id) => !flow.nodeIds.includes(id))
    )
      throw Error('invalid_permutation');
    await request(flow.scheduleId, 'flow/program', 'PUT', {
      ...versions(flow),
      nodeIds,
    });
    await invalidateSchedules();
  },
  async refresh() {
    await invalidateSchedules();
  },
  async start(id: string, expectedRevision: number, idempotencyKey: string) {
    const result = receipt.parse(
      await request(id, 'trials', 'POST', { expectedRevision, idempotencyKey })
    );
    if (result.revision !== expectedRevision)
      throw Error('trial_revision_mismatch');
    invalidateTrial(id);
    return result;
  },
  async trial(id: string, runId?: string, signal?: AbortSignal) {
    const result = trial
      .nullable()
      .parse(
        await request(
          id,
          runId ? `trials?runId=${encodeURIComponent(runId)}` : 'trials',
          'GET',
          undefined,
          signal
        )
      );
    if (runId && result?.runId !== runId) throw Error('trial_id_mismatch');
    return result;
  },
  async stop(id: string, runId: string) {
    await request(id, 'trials/stop', 'POST', { runId });
    invalidateTrial(id);
  },
  async usage(id: string, runId: string, signal?: AbortSignal) {
    const result = usage
      .parse(await request(id, 'runs/usage', 'POST', { runs: [runId] }, signal))
      .find((r) => r.runId === runId);
    if (!result?.total.calls) return;
    const partial =
      result.partial ||
      result.total.unpricedCalls > 0 ||
      result.total.costMicros == null;
    // countedCostMicros is only the plan allowance, excluding user keys.
    const micros = result.total.costMicros;
    if (micros == null || (partial && micros === 0)) return;
    return { partial, micros };
  },
};
export type RoutineFlowApi = typeof routineFlowApi;
