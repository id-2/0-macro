import { simulate } from '@rox-one/machine';
import type { TaskPlan } from '@service-scheduled-action/generated/schemas';
import { describe, expect, it } from 'vitest';
import type { ScheduleDraft } from './draft';
import { createEmptyDraft } from './routine-draft';
import {
  hasPlanSteps,
  planDraftRequest,
  TASK_PLAN_MACHINE,
  type TaskPlanEvent,
} from './task-plan';

const plan: TaskPlan = {
  goal: 'A digest of open invoices is in #finance',
  steps: [
    { title: 'Find invoices', description: 'Read unpaid invoices', uses: [] },
    { title: 'Write digest', description: 'Sum them up', uses: [0] },
  ],
};
const run = (...events: TaskPlanEvent[]) =>
  simulate(TASK_PLAN_MACHINE, { t: 'idle' }, events).state;
const planned: TaskPlanEvent = {
  t: 'previewed',
  answer: { kind: 'preview', preview: { outcome: 'plan', ...plan } },
};

describe('previewing a task’s plan', () => {
  it('plans again with the question and its answer', () => {
    const asked: TaskPlanEvent = {
      t: 'previewed',
      answer: {
        kind: 'preview',
        preview: { outcome: 'clarification', question: 'Which channel?' },
      },
    };
    const preview: TaskPlanEvent = { t: 'preview', task: ' Send a digest ' };
    expect(run(preview, asked, { t: 'answer', answer: '  ' }).t).toBe(
      'question'
    );
    expect(run(preview, asked, { t: 'answer', answer: ' #finance ' })).toEqual({
      t: 'planning',
      task: 'Send a digest\n\nWhich channel?\n#finance',
    });
  });

  it('offers no routine for a task that is blocked', () => {
    const state = run(
      { t: 'preview', task: 'Pay it' },
      {
        t: 'previewed',
        answer: {
          kind: 'preview',
          preview: {
            outcome: 'blocked',
            reason: 'not_allowed',
            explanation: 'Payments are not allowed',
          },
        },
      },
      { t: 'draft' }
    );
    expect(state).toMatchObject({ t: 'blocked', reason: 'not_allowed' });
  });

  it('keeps the plan when drafting a routine from it fails', () => {
    expect(
      run(
        { t: 'preview', task: 'Digest' },
        planned,
        { t: 'draft' },
        { t: 'draft-failed', error: 'Too slow' }
      )
    ).toEqual({ t: 'planned', task: 'Digest', plan, error: 'Too slow' });
  });

  it('plans the same task again after a failure', () => {
    expect(
      run(
        { t: 'preview', task: 'Digest' },
        { t: 'previewed', answer: { kind: 'failed', reason: 'unanswered' } },
        { t: 'retry' }
      )
    ).toEqual({ t: 'planning', task: 'Digest' });
  });
});

describe('the request for a planned task’s routine', () => {
  it('carries the task and what each step does and uses', () => {
    const request = planDraftRequest('Send a digest', plan);
    expect(request).toContain('Send a digest');
    expect(request).toContain('1. Find invoices: Read unpaid invoices\n');
    expect(request).toContain('(uses the result of step 1)');
  });

  it('drops descriptions before it outgrows the drafter, never the task', () => {
    const long: TaskPlan = {
      ...plan,
      steps: plan.steps.map((step) => ({
        ...step,
        description: 'd'.repeat(1_000),
      })),
    };
    const task = 'x'.repeat(2_500);
    const request = planDraftRequest(task, long);
    expect(request).toContain(task);
    expect(request).toContain('1. Find invoices\n2. Write digest');
    expect([...(request ?? '')].length).toBeLessThanOrEqual(4_000);
    expect(planDraftRequest('x'.repeat(3_900), plan)).toBeUndefined();
  });
});

it('confirms only a code step followed by an agent step', () => {
  const base = createEmptyDraft('model');
  const agent = {
    id: 'a',
    kind: 'agent' as const,
    instructions: 'Sum up',
    target: base.target,
  };
  const code = {
    id: 'c',
    kind: 'code' as const,
    title: 'Collect',
    summary: '',
    source: '',
    knobs: [],
  };
  const withSteps = (...steps: NonNullable<ScheduleDraft['steps']>) =>
    hasPlanSteps({ ...base, steps });
  expect(withSteps(code, agent)).toBe(true);
  expect(withSteps(agent, code)).toBe(false);
  expect(withSteps(code, agent, agent)).toBe(false);
  expect(hasPlanSteps(base)).toBe(false);
  expect(hasPlanSteps(undefined)).toBe(false);
});
