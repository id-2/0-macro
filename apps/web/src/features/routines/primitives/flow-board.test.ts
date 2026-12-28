import { createRoot, createSignal } from 'solid-js';
import { afterEach, expect, it, vi } from 'vitest';
import type { BoundFlow, RoutineFlowApi } from '../queries/routine-flow';
import { createFlowBoard } from './flow-board';

const first: BoundFlow = {
  scheduleId: 'a',
  revision: 2,
  layoutRevision: 0,
  nodeIds: ['code', 'bot'],
  stepKinds: ['code', 'agent'],
  positions: [],
};
const close: (() => void)[] = [];
afterEach(() => {
  for (const dispose of close.splice(0)) dispose();
});
function setup() {
  const load = vi.fn<RoutineFlowApi['load']>().mockResolvedValue(first);
  const position = vi.fn<RoutineFlowApi['position']>();
  const reorder = vi.fn<RoutineFlowApi['reorder']>();
  const [rev, setRev] = createSignal(2);
  const [locked, setLocked] = createSignal(false);
  const flow = createRoot((dispose) => {
    close.push(dispose);
    return createFlowBoard(
      { load, position, reorder, refresh: async () => {} },
      { id: () => first.scheduleId, revision: rev, readOnly: locked }
    );
  });
  return { flow, load, position, reorder, setRev, setLocked };
}
it('checks and reopens without writing, and keeps history read-only', async () => {
  const { flow, position, reorder, setLocked } = setup();
  await vi.waitFor(() => expect(flow.board()).toEqual(first));
  expect(await flow.validate()).toBe(true);
  await flow.refresh();
  setLocked(true);
  expect(await flow.position({})).toBe(false);
  expect(await flow.reorder(['bot', 'code'])).toBe(false);
  expect(position).not.toHaveBeenCalled();
  expect(reorder).not.toHaveBeenCalled();
});
it('rolls a rejected layout back and keeps both revisions until explicit reload', async () => {
  const { flow, load, position, reorder } = setup();
  await vi.waitFor(() => expect(flow.board()).toEqual(first));
  const winner = { ...first, layoutRevision: 1 };
  load.mockResolvedValue(winner);
  position.mockRejectedValue(new Error('409'));
  expect(await flow.position({ code: { x: 12, y: 34 } })).toBe(false);
  expect(flow.board()).toEqual(first);
  expect(flow.conflict()).toEqual(winner);
  expect(await flow.reorder(['bot', 'code'])).toBe(false);
  expect(reorder).not.toHaveBeenCalled();
  await flow.refresh();
  expect(flow.conflict()).toBeUndefined();
  expect(flow.board()).toEqual(winner);
});
it('discards a late layout receipt after switching revisions', async () => {
  const { flow, load, position, setRev } = setup();
  await vi.waitFor(() => expect(flow.board()).toEqual(first));
  const pending = Promise.withResolvers<BoundFlow>();
  position.mockReturnValue(pending.promise);
  const save = flow.position({ code: { x: 1, y: 2 } });
  const current = { ...first, revision: 3 };
  load.mockResolvedValue(current);
  setRev(3);
  await vi.waitFor(() => expect(flow.board()).toEqual(current));
  pending.resolve({ ...first, layoutRevision: 1 });
  await save;
  expect(flow.board()).toEqual(current);
});
