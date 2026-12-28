import type {
  ConfirmRoutinePlan,
  RoutinePlan,
} from '@service-scheduled-action/generated/schemas';
import { createRoot, createSignal } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { HistoryRecord } from '../core/history';
import type { ConfirmAnswer } from '../core/plan-confirmation';
import { createPlanConfirmation } from './plan-confirmation';

const resource = { type: 'agent' as const, id: 'run-1' };
let dispose: (() => void) | undefined;
afterEach(() => dispose?.());

/** Every plan read carries its own confirmation, as the server's do. */
function setup(answers: ConfirmAnswer[]) {
  const [configurationKey, setKey] = createSignal('v1');
  const [history, setHistory] = createSignal<HistoryRecord[]>([]);
  let reads = 0;
  const load = vi.fn(async (): Promise<RoutinePlan | undefined> => {
    reads += 1;
    return {
      version: configurationKey(),
      confirmation_id: `confirmation-${reads}`,
      first: { title: 'Collect', summary: 'Reads mail', source: 'main()' },
      second: { instructions: 'Sum up' },
    };
  });
  const confirm = vi.fn(
    async (_confirmation: ConfirmRoutinePlan): Promise<ConfirmAnswer> =>
      answers.shift() ?? { kind: 'refused' }
  );
  const panel = createRoot((end) => {
    dispose = end;
    return createPlanConfirmation({ configurationKey, history, load, confirm });
  });
  const reach = (t: string) =>
    vi.waitFor(() => expect(panel.state().t).toBe(t));
  const review = async () => {
    panel.review();
    await reach('reviewing');
  };
  return { panel, load, confirm, setKey, setHistory, reach, review };
}

describe('confirming a routine’s plan', () => {
  it('confirms the version shown once and follows its run', async () => {
    const { panel, confirm, setHistory, reach, review } = setup([
      { kind: 'started', resource },
    ]);
    await review();
    panel.confirm();
    panel.confirm();
    await reach('started');
    expect(confirm.mock.calls).toEqual([
      [{ version: 'v1', confirmation_id: 'confirmation-1' }],
    ]);
    expect(panel.run()?.outcome).toBe('running');
    // An earlier run's result is not this run's.
    setHistory([
      { id: 'h0', resource: { type: 'agent', id: 'run-0' }, success: false },
    ]);
    expect(panel.run()?.outcome).toBe('running');
    setHistory([{ id: 'h1', resource, success: true }]);
    expect(panel.run()?.outcome).toBe('succeeded');
  });

  it('follows a run that starts before its agent has a session', async () => {
    const { panel, setHistory, reach, review } = setup([
      { kind: 'started', runId: 'h1' },
    ]);
    await review();
    panel.confirm();
    await reach('started');
    setHistory([{ id: 'h0', resource, success: false }]);
    expect(panel.run()?.outcome).toBe('running');
    setHistory([{ id: 'h1', resource, success: true }]);
    expect(panel.run()).toMatchObject({
      outcome: 'succeeded',
      record: { resource },
    });
  });

  it('follows no run when the server names none', async () => {
    const { panel, reach, review } = setup([{ kind: 'started' }]);
    await review();
    panel.confirm();
    await reach('started');
    expect(panel.run()).toBeUndefined();
  });

  it('confirms again under the same id when no answer came', async () => {
    const { panel, load, confirm, reach, review } = setup([
      { kind: 'unanswered' },
      { kind: 'started', resource },
    ]);
    await review();
    panel.confirm();
    await vi.waitFor(() =>
      expect(panel.state()).toMatchObject({ unanswered: true })
    );
    panel.confirm();
    await reach('started');
    expect(load).toHaveBeenCalledTimes(1);
    expect(confirm.mock.calls.map(([sent]) => sent.confirmation_id)).toEqual([
      'confirmation-1',
      'confirmation-1',
    ]);
  });

  it('never confirms a plan the routine has moved on from', async () => {
    const { panel, confirm, setKey, reach, review } = setup([
      { kind: 'started', resource },
    ]);
    await review();
    setKey('v2');
    expect(panel.outdated()).toBe(true);
    panel.confirm();
    expect(panel.state().t).toBe('reviewing');
    expect(confirm).not.toHaveBeenCalled();
    panel.review();
    await vi.waitFor(() => expect(panel.outdated()).toBe(false));
    await reach('reviewing');
    panel.confirm();
    await reach('started');
    expect(confirm).toHaveBeenCalledWith({
      version: 'v2',
      confirmation_id: 'confirmation-2',
    });
  });

  it('drops the plan when the server says it no longer holds', async () => {
    const { panel, reach, review } = setup([{ kind: 'conflict' }]);
    await review();
    panel.confirm();
    await reach('closed');
    expect(panel.state()).toEqual({ t: 'closed', notice: 'conflict' });
  });

  it('reviews again after a refusal, which may have used the id up', async () => {
    const { panel, confirm, reach, review } = setup([
      { kind: 'refused', message: 'Connect the app' },
      { kind: 'started', resource },
    ]);
    await review();
    panel.confirm();
    await reach('closed');
    expect(panel.state()).toEqual({
      t: 'closed',
      notice: 'refused',
      message: 'Connect the app',
    });
    await review();
    panel.confirm();
    await reach('started');
    expect(confirm.mock.calls.map(([sent]) => sent.confirmation_id)).toEqual([
      'confirmation-1',
      'confirmation-2',
    ]);
  });

  it('keeps warning about an unanswered confirmation once its plan is left', async () => {
    const { panel, review } = setup([{ kind: 'unanswered' }]);
    await review();
    panel.confirm();
    await vi.waitFor(() =>
      expect(panel.state()).toMatchObject({ unanswered: true })
    );
    panel.close();
    expect(panel.state()).toMatchObject({ t: 'closed', unsettled: true });
    await review();
    expect(panel.state()).toMatchObject({ unsettled: true });
  });

  it('ignores a plan that arrives after the panel closed', async () => {
    const { panel, load } = setup([]);
    let answer: (plan: undefined) => void = () => {};
    load.mockReturnValueOnce(
      new Promise((resolve) => {
        answer = resolve;
      })
    );
    panel.review();
    panel.close();
    answer(undefined);
    await Promise.resolve();
    expect(panel.state()).toMatchObject({ t: 'closed' });
  });
});
