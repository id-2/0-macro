import { openAgentsPage } from '@app/features/agents-view/primitives/open-page';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { t } from '@app/lib/i18n';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { useSplitPanelOrThrow } from '@components/app/split-layout/layoutUtils';
import { useHasPaidAccess } from '@core/auth/license';
import { defaultModelForPlan } from '@core/component/AI/constant';
import { toast } from '@core/component/Toast/Toast';
import {
  enableRoutineBackgroundDrafts,
  enableRoutineStarterTemplates,
} from '@core/constant/featureFlags';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { type JSX, Show } from 'solid-js';
import { useRoutineSuggestionsEnabled } from '../routine-suggestions/queries/routine-suggestions';
import { TaskPlanPreview } from './components/task-plan';
import type { ScheduleDraft } from './core/draft';
import { clampDescription } from './core/routine-draft';
import { availableTemplates, newRoutineDraft } from './core/routine-templates';
import { hasPlanSteps, planDraftRequest } from './core/task-plan';
import { createTaskPlan } from './primitives/task-plan';
import { useRoutineCatalog } from './queries/catalog';
import { composeRoutine } from './queries/compose-routine';
import { previewTaskPlan } from './queries/task-plan';
import { RoutineAiComposer, useComposerContext } from './routine-ai-composer';
import { RoutineBackgroundDrafts } from './routine-background-drafts';
import { startRoutineDraft } from './routine-draft-start';
import { routineContent, routineListSearch } from './routine-navigation';
import { MobileRoutineCreatorView } from './views/mobile/routine-creator';
import { RoutineCreatorView } from './views/routine-creator';

/**
 * Production composition for New routine in the shared creation popover. A
 * choice closes it and opens the new routine's page with that draft.
 */
export function RoutineCreator(
  props: {
    /** Opens the new routine's page; by default in the Agents workspace. */
    onStart?: () => void;
  } = {}
) {
  const panel = useSplitPanelOrThrow();
  const layout = useSplitLayout();
  const hasPaidAccess = useHasPaidAccess();
  const defaultModel = () => defaultModelForPlan(hasPaidAccess());
  const background = useFeatureFlag(enableRoutineBackgroundDrafts);
  const starterTemplates = useFeatureFlag(enableRoutineStarterTemplates);
  const catalog = useRoutineCatalog();
  const suggestionsEnabled = useRoutineSuggestionsEnabled();
  // The page reads its first draft from the unsent-draft store.
  const open = () => {
    panel.handle.close();
    if (props.onStart) props.onStart();
    else openAgentsPage(layout, 'routines', { routineId: 'new' });
  };
  const start = (draft: ScheduleDraft) => {
    startRoutineDraft(draft);
    open();
  };
  const context = () => ({ defaultModel: defaultModel(), codeSteps: true });
  const blank = () => newRoutineDraft(undefined, context());
  const startFresh = () => start(blank());
  const apply = (draft: ScheduleDraft, description: string) => {
    const asked = clampDescription(description);
    start(asked ? { ...draft, description: asked } : draft);
  };

  const composerContext = useComposerContext({
    defaultModel,
    decisionsEnabled: () => true,
  });
  const taskPlan = createTaskPlan({
    preview: previewTaskPlan,
    draft: async (task, plan, left) => {
      const request = planDraftRequest(task, plan);
      return request
        ? await composeRoutine(request, composerContext(), left)
        : t('taskPlan.tooLongToDraft');
    },
    // A plan is confirmed and run while its routine is off.
    onDrafted: (draft, task) => {
      apply({ ...draft, enabled: false }, task);
      if (!hasPlanSteps(draft))
        toast.alert(t('taskPlan.otherSteps'), {
          subtext: t('taskPlan.otherStepsWhy'),
        });
    },
  });
  const planOnScreen = () => {
    const state = taskPlan.state();
    return state.t === 'idle' ? undefined : state;
  };
  /** A plan takes the describe box's place, as a draft under way does. */
  const drafting = (slots: CreatorSlots) => (
    <Show when={planOnScreen()} fallback={slots.drafting}>
      {(state) => (
        <TaskPlanPreview
          state={state()}
          onAnswer={taskPlan.answer}
          onRetry={taskPlan.retry}
          onCreate={taskPlan.draft}
          onBack={taskPlan.leave}
        />
      )}
    </Show>
  );

  // Discover is where the whole template library is.
  const browseDiscover = () => {
    panel.handle.close();
    layout.openWithSplit(routineContent(), {
      activate: true,
      search: { [routineListSearch.namespace]: { tab: ['discover'] } },
    });
  };

  const view = (slots: CreatorSlots) => (
    <Show
      when={isTouchDevice()}
      fallback={
        <RoutineCreatorView
          templates={
            starterTemplates().enabled
              ? availableTemplates(catalog(), true)
              : []
          }
          describe={slots.describe()}
          drafting={drafting(slots)}
          onBrowseDiscover={suggestionsEnabled() ? browseDiscover : undefined}
          onStartFresh={startFresh}
          onTemplate={(template) => start(newRoutineDraft(template, context()))}
          onClose={() => panel.handle.close()}
        />
      }
    >
      <MobileRoutineCreatorView
        describe={slots.describe()}
        drafting={drafting(slots)}
      />
    </Show>
  );

  return (
    <Show
      when={background().enabled}
      fallback={view({
        describe: () => (
          <RoutineAiComposer
            apply={apply}
            current={blank}
            taskPlan={taskPlan}
            defaultModel={defaultModel()}
            decisionsEnabled
          />
        ),
      })}
    >
      <RoutineBackgroundDrafts
        defaultModel={defaultModel()}
        decisionsEnabled
        open={open}
        taskPlan={taskPlan}
      >
        {view}
      </RoutineBackgroundDrafts>
    </Show>
  );
}

type CreatorSlots = {
  describe(): JSX.Element;
  drafting?: JSX.Element;
};
