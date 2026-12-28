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
  vi.useRealTimers();
});
function setup() {
  const start = vi.fn<RoutineFlowApi['start']>().mockResolvedValue(running);
  const stop = vi.fn<RoutineFlowApi['stop']>();
  const trial = vi.fn<RoutineFlowApi['trial']>().mockResolvedValue(null);
  const usage = vi.fn<RoutineFlowApi['usage']>();
  const refreshHistory = vi.fn(async () => {});
  const invalidateTrial = vi.fn();
  const [revision, setRevision] = createSignal(2);
  const flow = createRoot((dispose) => {
    close.push(dispose);
    return createFlowTrial(
      { start, stop, trial, usage, invalidateTrial },
      { id: () => 'schedule', revision, allowed: () => true, refreshHistory }
    );
  });
  return {
    flow,
    trial,
    usage,
    stop,
    start,
    refreshHistory,
    invalidateTrial,
    setRevision,
  };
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

it('refreshes an immediately finished receipt and reads late usage', async () => {
  const { flow, start, trial, usage, refreshHistory, invalidateTrial } =
    setup();
  await vi.waitFor(() => expect(flow.ready()).toBe(true));
  vi.useFakeTimers();
  trial.mockResolvedValueOnce({ ...running, status: 'completed' });
  usage
    .mockResolvedValueOnce(undefined)
    .mockResolvedValueOnce({ partial: true, micros: 10 })
    .mockResolvedValueOnce({ partial: false, micros: 18 });
  await flow.act('start');
  expect(trial.mock.lastCall?.[1]).toBe('one');
  expect(invalidateTrial).toHaveBeenCalledWith('schedule');
  expect(refreshHistory).toHaveBeenCalledOnce();
  await vi.advanceTimersByTimeAsync(1500);
  expect(flow.usage()).toEqual({ partial: true, micros: 10 });
  await vi.advanceTimersByTimeAsync(4500);
  expect(flow.usage()).toEqual({ partial: false, micros: 18 });
  expect(usage).toHaveBeenCalledTimes(3);
  expect(start).toHaveBeenCalledOnce();
});

it('does not carry price or retries across a newer trial', async () => {
  const { flow, trial, usage } = setup();
  await vi.waitFor(() => expect(flow.ready()).toBe(true));
  vi.useFakeTimers();
  trial.mockResolvedValueOnce({ ...running, status: 'failed' });
  usage.mockResolvedValueOnce({ partial: true, micros: 10 });
  await flow.act('start');
  expect(flow.usage()?.micros).toBe(10);
  trial.mockResolvedValue({ ...running, runId: 'two' });
  await flow.refresh();
  expect(trial.mock.lastCall?.[1]).toBeUndefined();
  expect(flow.trial()?.runId).toBe('two');
  expect(flow.usage()).toBeUndefined();
  await vi.advanceTimersByTimeAsync(2000);
  expect(trial.mock.lastCall?.[1]).toBe('two');
  expect(usage).toHaveBeenCalledOnce();
});

it('stops polling an unconfirmed outcome and accepts a late result on refresh', async () => {
  const { flow, trial, usage, start, stop, refreshHistory } = setup();
  await vi.waitFor(() => expect(flow.ready()).toBe(true));
  vi.useFakeTimers();
  trial.mockResolvedValueOnce(running).mockResolvedValueOnce({
    ...running,
    claimExpired: true,
  });
  usage.mockResolvedValue(undefined);
  await flow.act('start');
  await vi.advanceTimersByTimeAsync(2000);
  expect(flow.running()).toBe(false);
  expect(flow.trial()?.status).toBe('running');
  expect(flow.trial()?.claimExpired).toBe(true);
  await flow.act('stop');
  expect(stop).not.toHaveBeenCalled();
  const reads = trial.mock.calls.length;
  await vi.advanceTimersByTimeAsync(60_000);
  expect(trial).toHaveBeenCalledTimes(reads);
  expect(usage).toHaveBeenCalledOnce();
  trial.mockResolvedValueOnce({ ...running, status: 'completed' });
  usage.mockResolvedValueOnce({ partial: false, micros: 18 });
  await flow.refresh();
  expect(flow.trial()?.status).toBe('completed');
  expect(refreshHistory).toHaveBeenCalledTimes(2);
  expect(flow.usage()?.micros).toBe(18);
  expect(start).toHaveBeenCalledOnce();
});

it('keeps a trial awaiting its owner pinned to its run', async () => {
  const { flow, trial } = setup();
  await vi.waitFor(() => expect(flow.ready()).toBe(true));
  vi.useFakeTimers();
  trial.mockResolvedValue({ ...running, status: 'waiting_for_owner' });
  await flow.act('start');
  await vi.advanceTimersByTimeAsync(2000);
  expect(flow.running()).toBe(true);
  expect(trial.mock.lastCall?.[1]).toBe('one');
});
