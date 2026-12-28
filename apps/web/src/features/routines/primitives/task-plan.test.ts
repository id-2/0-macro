import { createRoot } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ScheduleDraft } from '../core/draft';
import { createEmptyDraft } from '../core/routine-draft';
import type { PreviewAnswer } from '../core/task-plan';
import { createTaskPlan } from './task-plan';

const plan = {
  goal: 'Done',
  steps: [{ title: 'Read', description: 'Reads mail', uses: [] }],
};
const planned: PreviewAnswer = {
  kind: 'preview',
  preview: { outcome: 'plan', ...plan },
};
let dispose: (() => void) | undefined;
afterEach(() => dispose?.());

function setup(options: {
  preview?: (task: string, left: AbortSignal) => Promise<PreviewAnswer>;
  draft?: () => Promise<ScheduleDraft | string>;
}) {
  const onDrafted = vi.fn();
  const taskPlan = createRoot((end) => {
    dispose = end;
    return createTaskPlan({
      preview: options.preview ?? (async () => planned),
      draft: options.draft ?? (async () => createEmptyDraft('model')),
      onDrafted,
    });
  });
  return { taskPlan, onDrafted };
}

describe('planning a task in New routine', () => {
  it('hands over a drafted routine with the task it came from', async () => {
    const { taskPlan, onDrafted } = setup({});
    taskPlan.preview('Sort mail');
    await vi.waitFor(() => expect(taskPlan.state().t).toBe('planned'));
    expect(onDrafted).not.toHaveBeenCalled();
    taskPlan.draft();
    await vi.waitFor(() =>
      expect(onDrafted).toHaveBeenCalledWith(
        createEmptyDraft('model'),
        'Sort mail'
      )
    );
    expect(taskPlan.state().t).toBe('idle');
  });

  it('gives the task back, and drops its answer, when the plan is left', async () => {
    let answer: (value: PreviewAnswer) => void = () => {};
    let signal: AbortSignal | undefined;
    const { taskPlan } = setup({
      preview: (_task, left) => {
        signal = left;
        return new Promise((resolve) => {
          answer = resolve;
        });
      },
    });
    taskPlan.preview('Sort mail');
    taskPlan.leave();
    expect(signal?.aborted).toBe(true);
    answer(planned);
    await Promise.resolve();
    expect(taskPlan.state().t).toBe('idle');
    expect(taskPlan.leftTask()).toBe('Sort mail');
    taskPlan.forgetTask();
    expect(taskPlan.leftTask()).toBeUndefined();
  });

  it('opens nothing when a draft finishes after the plan was left', async () => {
    let finish: (draft: ScheduleDraft) => void = () => {};
    const { taskPlan, onDrafted } = setup({
      draft: () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    });
    taskPlan.preview('Sort mail');
    await vi.waitFor(() => expect(taskPlan.state().t).toBe('planned'));
    taskPlan.draft();
    taskPlan.leave();
    finish(createEmptyDraft('model'));
    await Promise.resolve();
    expect(onDrafted).not.toHaveBeenCalled();
  });
});
