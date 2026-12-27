import type { MachineDef, Transition } from '@rox-one/machine';
import type {
  BlockedReason,
  PlanPreview,
  PlanStep,
  TaskPlan,
} from '@service-scheduled-action/generated/schemas';
import { match } from 'ts-pattern';
import type { ScheduleDraft } from './draft';
import { draftSteps } from './routine-draft';

/** Why a task's plan couldn't be previewed. */
export type PreviewFailure =
  /** The task, with any answers added to it, is empty or too long. */
  | 'invalid_task'
  | 'usage_limit'
  /** The request got no answer. */
  | 'unanswered'
  /** AI failed or answered with something that isn't a plan. */
  | 'unavailable';

export type PreviewAnswer =
  | { kind: 'preview'; preview: PlanPreview }
  | { kind: 'failed'; reason: PreviewFailure };

/**
 * Previewing a task's plan in New routine, and drafting a routine from it.
 *
 * Lifecycle:  idle → planning → question | blocked | planned | failed
 *             question → planning (with the answer), planned → drafting
 *
 * `task` is the person's words, with the answers they gave. Nothing here is
 * saved; only the draft opened at the end can become a routine.
 */
export type TaskPlanState =
  | { readonly t: 'idle' }
  | { readonly t: 'planning'; readonly task: string }
  | { readonly t: 'question'; readonly task: string; readonly question: string }
  | {
      readonly t: 'blocked';
      readonly task: string;
      readonly reason: BlockedReason;
      readonly explanation: string;
    }
  | {
      readonly t: 'planned';
      readonly task: string;
      readonly plan: TaskPlan;
      /** Why the last try at drafting a routine from it failed. */
      readonly error?: string;
    }
  | {
      readonly t: 'failed';
      readonly task: string;
      readonly reason: PreviewFailure;
    }
  | { readonly t: 'drafting'; readonly task: string; readonly plan: TaskPlan };

export type TaskPlanEvent =
  | { readonly t: 'preview'; readonly task: string }
  | { readonly t: 'answer'; readonly answer: string }
  | { readonly t: 'previewed'; readonly answer: PreviewAnswer }
  | { readonly t: 'retry' }
  | { readonly t: 'draft' }
  | { readonly t: 'draft-failed'; readonly error: string }
  | { readonly t: 'close' };

type Result = Transition<TaskPlanState, never> | undefined;

/** The task with the answer to what its plan asked, as the next preview reads it. */
export function answeredTask(
  task: string,
  question: string,
  answer: string
): string {
  return `${task}\n\n${question}\n${answer.trim()}`;
}

function previewed(task: string, answer: PreviewAnswer): TaskPlanState {
  if (answer.kind === 'failed')
    return { t: 'failed', task, reason: answer.reason };
  return match(answer.preview)
    .returnType<TaskPlanState>()
    .with({ outcome: 'clarification' }, ({ question }) => ({
      t: 'question',
      task,
      question,
    }))
    .with({ outcome: 'blocked' }, ({ reason, explanation }) => ({
      t: 'blocked',
      task,
      reason,
      explanation,
    }))
    .with({ outcome: 'plan' }, ({ goal, steps }) => ({
      t: 'planned',
      task,
      plan: { goal, steps },
    }))
    .exhaustive(() => ({ t: 'failed', task, reason: 'unavailable' }));
}

/** Every state but idle can be closed; the rest ignore a new preview. */
const closing = (event: TaskPlanEvent): Result =>
  event.t === 'close' ? { state: { t: 'idle' } } : undefined;

export const TASK_PLAN_MACHINE: MachineDef<TaskPlanState, TaskPlanEvent> = {
  idle: {
    on: (_state, event) =>
      event.t === 'preview' && event.task.trim()
        ? { state: { t: 'planning', task: event.task.trim() } }
        : undefined,
  },
  planning: {
    on: ({ task }, event) =>
      event.t === 'previewed'
        ? { state: previewed(task, event.answer) }
        : closing(event),
  },
  question: {
    on: ({ task, question }, event) =>
      event.t === 'answer' && event.answer.trim()
        ? {
            state: {
              t: 'planning',
              task: answeredTask(task, question, event.answer),
            },
          }
        : closing(event),
  },
  blocked: { on: (_state, event) => closing(event) },
  planned: {
    on: ({ task, plan }, event) =>
      event.t === 'draft'
        ? { state: { t: 'drafting', task, plan } }
        : closing(event),
  },
  failed: {
    on: ({ task }, event) =>
      event.t === 'retry' ? { state: { t: 'planning', task } } : closing(event),
  },
  drafting: {
    on: ({ task, plan }, event) =>
      event.t === 'draft-failed'
        ? { state: { t: 'planned', task, plan, error: event.error } }
        : closing(event),
  },
};

/** The longest request the drafter reads, in characters. */
const MAX_DRAFT_REQUEST_CHARS = 4_000;

/**
 * What AI is asked to draft for a planned task. Only a routine of one code
 * step and the Ask AI step that reads its output can be confirmed and run as a
 * plan, so the plan's steps are fitted into those two.
 *
 * A plan too long for the drafter goes by its steps' titles. Undefined when
 * even that doesn't fit: the task itself is never cut.
 */
export function planDraftRequest(
  task: string,
  plan: TaskPlan
): string | undefined {
  const request = (line: (step: PlanStep) => string) =>
    [
      task,
      `Follow this plan. Its goal: ${plan.goal}`,
      plan.steps.map((step, index) => `${index + 1}. ${line(step)}`).join('\n'),
      'Write it as exactly two steps: one code step that collects what is needed and returns it, then one Ask AI step that reads that output and does the rest. If the task names no time, still give it a schedule; it starts switched off and is run by hand.',
    ].join('\n\n');
  return [
    request((step) => {
      const uses = step.uses.map((used) => used + 1).join(', ');
      return `${step.title}: ${step.description}${uses ? ` (uses the result of step ${uses})` : ''}`;
    }),
    request((step) => step.title),
  ].find((text) => [...text].length <= MAX_DRAFT_REQUEST_CHARS);
}

/** Whether a routine is the one shape a plan can be confirmed for. */
export function hasPlanSteps(draft: ScheduleDraft | undefined): boolean {
  if (!draft) return false;
  const [first, second, ...rest] = draftSteps(draft);
  return first?.kind === 'code' && second?.kind === 'agent' && !rest.length;
}
