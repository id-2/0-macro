import { fireAndForget } from '@core/util/fireAndForget';
import { type JSX, Show, untrack } from 'solid-js';
import { RoutineDescribe } from './components/routine-describe';
import { RoutineDraftProgress } from './components/routine-draft-progress';
import { RoutineDraftReady } from './components/routine-draft-ready';
import { useDraftsOnScreen } from './context/drafts-on-screen';
import { draftMilestones } from './core/draft-progress';
import { openDraftJob } from './open-draft-job';
import {
  createDraftJobDialog,
  type RestoredRequest,
} from './primitives/draft-job-dialog';
import type { TaskPlanControls } from './primitives/task-plan';
import {
  discardDraftJob,
  draftJobName,
  reportDraftJob,
  startDraftJob,
  useDraftJobs,
} from './queries/draft-jobs';
import { useComposerContext } from './routine-ai-composer';

/** What New routine shows for a background draft. */
export type BackgroundDraftSlots = {
  /** A draft under way, in place of the describe box; nothing otherwise. */
  drafting: JSX.Element;
  /** The describe box, with a finished draft waiting above it. */
  describe(): JSX.Element;
};

// The describe box is mounted once per request put back in it.
const NOTHING_RESTORED: RestoredRequest = { description: '' };

/**
 * Production composition for New routine's background drafts
 * (`enable-routine-background-drafts-v2`): the draft carries on when the dialog
 * closes, and the app's pill and toasts report it from then on.
 */
export function RoutineBackgroundDrafts(props: {
  defaultModel: string;
  decisionsEnabled: boolean;
  /** Shows the new routine's page once its first draft is stored. */
  open(): void;
  /** Previews what AI would do for the description, before drafting. */
  taskPlan?: Pick<TaskPlanControls, 'preview' | 'leftTask' | 'forgetTask'>;
  children(slots: BackgroundDraftSlots): JSX.Element;
}) {
  const drafts = useDraftJobs(() => true);
  const context = useComposerContext({
    defaultModel: () => props.defaultModel,
    decisionsEnabled: () => props.decisionsEnabled,
  });
  const dialog = createDraftJobDialog({
    jobs: drafts.jobs,
    loaded: drafts.loaded,
    onScreen: useDraftsOnScreen(),
    start: (description) => startDraftJob(description, context()),
    open: (job, from) =>
      openDraftJob(job, {
        defaultModel: props.defaultModel,
        from,
        open: () => props.open(),
      }),
    discard: discardDraftJob,
    report: (job) => fireAndForget(reportDraftJob(job), 'routines'),
  });
  const drafting = () => {
    const view = dialog.view();
    return view.kind === 'drafting' ? view.job : undefined;
  };
  const describing = () => {
    const view = dialog.view();
    return view.kind === 'describe' ? view : undefined;
  };
  // The task of a plan just left wins over an older request put back. A new
  // draft forgets it, without remounting the box that asks for the draft.
  const putBack = (restored: RestoredRequest): RestoredRequest => {
    const task = untrack(() => props.taskPlan?.leftTask());
    return task ? { description: task } : restored;
  };
  const describeRoutine = (description: string) => {
    props.taskPlan?.forgetTask();
    return dialog.describe(description);
  };
  // A draft that can't open puts its own request back, with the reason.
  const reviewReady = () => {
    props.taskPlan?.forgetTask();
    dialog.review();
  };
  return props.children({
    get drafting() {
      return (
        <Show when={drafting()}>
          {(job) => (
            <RoutineDraftProgress
              request={job().request.description}
              milestones={draftMilestones(job().progress)}
              onCancel={dialog.cancel}
            />
          )}
        </Show>
      );
    },
    describe: () => (
      <>
        <Show when={describing()?.ready}>
          {(job) => (
            <RoutineDraftReady
              name={draftJobName(job())}
              request={job().request.description}
              onReview={reviewReady}
              onDiscard={dialog.discardReady}
            />
          )}
        </Show>
        <Show when={describing()?.restored ?? NOTHING_RESTORED} keyed>
          {(restored) => {
            const request = putBack(restored);
            return (
              <RoutineDescribe
                onDescribe={describeRoutine}
                onPreview={props.taskPlan?.preview}
                initialValue={request.description}
                initialError={request.error}
              />
            );
          }}
        </Show>
      </>
    ),
  });
}
