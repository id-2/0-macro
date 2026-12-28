import { fetchWithToken } from '@core/util/fetchWithToken';
import { ok } from 'neverthrow';
import { beforeEach, expect, it, vi } from 'vitest';
import { routineFlowApi as api, type BoundFlow } from './routine-flow';

vi.mock('@core/util/fetchWithToken', () => ({ fetchWithToken: vi.fn() }));
vi.mock('@core/constant/servers', () => ({
  SERVER_HOSTS: { 'scheduled-action': 'https://example.test' },
}));
vi.mock('@queries/client', () => ({
  queryClient: { invalidateQueries: vi.fn(async () => {}) },
}));
vi.mock('./schedules', () => ({ invalidateSchedules: vi.fn() }));

const scheduleId = '11223344-5566-4777-8000-000000000000';
const first = '11223344-5566-4777-8000-000000000001';
const second = '11223344-5566-4777-8000-000000000002';
const flow: BoundFlow = {
  scheduleId,
  revision: 3,
  layoutRevision: 1,
  nodeIds: [first, second],
  stepKinds: ['code', 'agent'],
  positions: [],
};
const request = vi.mocked(fetchWithToken);
beforeEach(() => {
  request.mockReset();
});

it('refuses cross-routine, cross-revision, duplicate or foreign data', async () => {
  for (const data of [
    { ...flow, scheduleId: first },
    { ...flow, revision: 4 },
    { ...flow, nodeIds: [first, first] },
    { ...flow, positions: [{ x: 1, y: 2, nodeId: scheduleId }] },
  ]) {
    request.mockResolvedValueOnce(ok(data));
    await expect(api.load(scheduleId, 3)).rejects.toThrow();
  }
});
it('sends both counters and a complete permutation only', async () => {
  for (const ids of [
    [first],
    [first, first],
    [first, scheduleId],
    [second, first, second],
  ])
    await expect(api.reorder(flow, ids)).rejects.toThrow('invalid_permutation');
  expect(request).not.toHaveBeenCalled();
  request.mockResolvedValueOnce(ok({}));
  await api.reorder(flow, [second, first]);
  expect(request).toHaveBeenCalledWith(
    expect.stringMatching(/\/flow\/program$/),
    expect.objectContaining({
      method: 'PUT',
      body: JSON.stringify({
        expectedRevision: 3,
        expectedLayoutRevision: 1,
        nodeIds: [second, first],
      }),
    })
  );
});
it('requires the personal session and refuses to follow a different or live run', async () => {
  const receipt = { runId: first, revision: 3, mode: 'dry_run' };
  request.mockResolvedValueOnce(ok({ ...receipt, mode: 'live' }));
  await expect(api.start(scheduleId, 3, second)).rejects.toThrow();
  request.mockResolvedValueOnce(
    ok({ ...receipt, status: 'completed', startedAt: '2026-01-01', drafts: [] })
  );
  await expect(api.trial(scheduleId, second)).rejects.toThrow(
    'trial_id_mismatch'
  );
  request.mockResolvedValueOnce(ok({}));
  await api.stop(scheduleId, first);
  expect(request.mock.calls.every(([, init]) => init?.personalSession)).toBe(
    true
  );
});
it('reports actual priced calls, keeps the allowance separate and never treats missing cost as free', async () => {
  const partial = {
    runId: first,
    partial: false,
    total: {
      calls: 3,
      unpricedCalls: 1,
      costMicros: 480,
      countedCostMicros: 0,
    },
  };
  request.mockResolvedValueOnce(ok([partial]));
  expect(await api.usage(scheduleId, first)).toEqual({
    partial: true,
    micros: 480,
  });
  request.mockResolvedValueOnce(
    ok([{ ...partial, total: { calls: 1, unpricedCalls: 1 } }])
  );
  expect(await api.usage(scheduleId, first)).toBeUndefined();
});
