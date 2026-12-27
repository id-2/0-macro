import { fireAndForget } from '@core/util/fireAndForget';
import { createSolidMachine } from '@rox-one/machine/solid';
import type { TaskPlan } from '@service-scheduled-action/generated/schemas';
import { createSignal } from 'solid-js';
import type { ScheduleDraft } from '../core/draft';
import {
  type PreviewAnswer,
  TASK_PLAN_MACHINE,
  type TaskPlanEvent,
  type TaskPlanState,
} from '../core/task-plan';

export type TaskPlanControls = ReturnType<typeof createTaskPlan>;

/** Previews a task's plan and drafts a routine from it, for New routine. */
export function createTaskPlan(options: {
  /** `left` aborts once nobody waits for the plan. */
  preview(task: string, left: AbortSignal): Promise<PreviewAnswer>;
  /** Drafts a routine; a string says why it couldn't. */
  draft(
    task: string,
    plan: TaskPlan,
    left: AbortSignal
  ): Promise<ScheduleDraft | string>;
  /** Opens the drafted routine, unsaved, for the person to review. */
  onDrafted(draft: ScheduleDraft, task: string): void;
}) {
  type Dispatch = (event: TaskPlanEvent) => void;
  const [leftTask, setLeftTask] = createSignal<string>();

  const loadPreview = async (
    task: string,
    left: AbortSignal,
    dispatch: Dispatch
  ) => {
    const answer = await options.preview(task, left);
    if (!left.aborted) dispatch({ t: 'previewed', answer });
  };
  const draftRoutine = async (
    { task, plan }: Extract<TaskPlanState, { t: 'drafting' }>,
    left: AbortSignal,
    dispatch: Dispatch
  ) => {
    const draft = await options.draft(task, plan, left);
    if (left.aborted) return;
    if (typeof draft === 'string') {
      dispatch({ t: 'draft-failed', error: draft });
      return;
    }
    dispatch({ t: 'close' });
    options.onDrafted(draft, task);
  };

  const machine = createSolidMachine<TaskPlanState, TaskPlanEvent>({
    initial: { t: 'idle' },
    def: TASK_PLAN_MACHINE,
    scopes: {
      planning: ({ task }, dispatch) => {
        const left = new AbortController();
        fireAndForget(loadPreview(task, left.signal, dispatch), 'routines');
        return () => left.abort();
      },
      drafting: (state, dispatch) => {
        const left = new AbortController();
        fireAndForget(draftRoutine(state, left.signal, dispatch), 'routines');
        return () => left.abort();
      },
    },
  });

  return {
    state: machine.state,
    preview: (task: string) => machine.dispatch({ t: 'preview', task }),
    answer: (answer: string) => machine.dispatch({ t: 'answer', answer }),
    retry: () => machine.dispatch({ t: 'retry' }),
    draft: () => machine.dispatch({ t: 'draft' }),
    /** Back to the describe box, which gets the task with its answers. */
    leave: () => {
      const state = machine.state();
      if (state.t !== 'idle') setLeftTask(state.task);
      machine.dispatch({ t: 'close' });
    },
    /** The task of the plan just left, until something else is asked for. */
    leftTask,
    forgetTask: () => setLeftTask(undefined),
  };
}
