import { createRoot, createSignal } from 'solid-js';
import { afterEach, expect, it, vi } from 'vitest';
import type { FlowTrial, RoutineFlowApi } from '../queries/routine-flow';
import { createFlowTrial } from './flow-trial';

const running: FlowTrial = {
  runId: 'one',
  revision: 2,
  status: 'running',
  startedAt: '2026-01-01',
  mode: 'dry_run',
  drafts: [],
};
const close: (() => void)[] = [];
afterEach(() => {
  for (const dispose of close.splice(0)) dispose();
});
function setup() {
  const start = vi.fn<RoutineFlowApi['start']>().mockResolvedValue(running);
  const stop = vi.fn<RoutineFlowApi['stop']>();
  const trial = vi.fn<RoutineFlowApi['trial']>().mockResolvedValue(null);
  const usage = vi.fn<RoutineFlowApi['usage']>();
  const refreshHistory = vi.fn(async () => {});
  const [revision, setRevision] = createSignal(2);
  const flow = createRoot((dispose) => {
    close.push(dispose);
    return createFlowTrial(
      { start, stop, trial, usage },
      { id: () => 'schedule', revision, allowed: () => true, refreshHistory }
    );
  });
  return { flow, trial, usage, stop, start, refreshHistory, setRevision };
}
it('coalesces double activation, retries the lost receipt and stops only that run', async () => {
  const { flow, start, stop, trial, usage, refreshHistory } = setup();
  await vi.waitFor(() => expect(flow.ready()).toBe(true));
  start.mockRejectedValueOnce(new Error('lost'));
  await Promise.all([flow.act('start'), flow.act('start')]);
  expect(start).toHaveBeenCalledTimes(1);
  expect(flow.retry()).toBe(true);
  trial.mockResolvedValueOnce(running);
  await flow.act('start');
  expect(start.mock.calls[1]).toEqual(start.mock.calls[0]);
  expect(flow.running()).toBe(true);
  await flow.act('start');
  expect(start).toHaveBeenCalledTimes(2);
  trial.mockResolvedValueOnce({ ...running, status: 'cancelled' });
  usage.mockResolvedValueOnce({ partial: true, micros: 8 });
  await flow.act('stop');
  expect(stop).toHaveBeenCalledWith('schedule', 'one');
  expect(flow.usage()).toEqual({ partial: true, micros: 8 });
  expect(refreshHistory).toHaveBeenCalledOnce();
});
it('does not attach a late receipt to the next revision', async () => {
  const { flow, start, setRevision } = setup();
  await vi.waitFor(() => expect(flow.ready()).toBe(true));
  const receipt = Promise.withResolvers<FlowTrial>();
  start.mockReturnValueOnce(receipt.promise);
  const pending = flow.act('start');
  setRevision(3);
  receipt.resolve(running);
  await pending;
  expect(flow.trial()).toBeUndefined();
  expect(flow.busy()).toBe(false);
});
