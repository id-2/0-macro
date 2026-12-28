import '../../../src/index.css';
import { RoutineDescribe } from '@app/features/routines/components/routine-describe';
import { TaskPlanPreview } from '@app/features/routines/components/task-plan';
import type { RoutineDetailSlots } from '@app/features/routines/context/routine-slots';
import type { ScheduleDraft } from '@app/features/routines/core/draft';
import { planDraftRequest } from '@app/features/routines/core/task-plan';
import { createTaskPlan } from '@app/features/routines/primitives/task-plan';
import { composeRoutine } from '@app/features/routines/queries/compose-routine';
import { routineFlowApi } from '@app/features/routines/queries/routine-flow';
import {
  createRoutineCreatorSource,
  createRoutineDetailSource,
} from '@app/features/routines/queries/routine-sources';
import { previewTaskPlan } from '@app/features/routines/queries/task-plan';
import { RoutineCreatorView } from '@app/features/routines/views/routine-creator';
import { RoutineDetailView } from '@app/features/routines/views/routine-detail';
import { setInterfaceLanguage } from '@app/lib/i18n/i18n';
import { isLanguage } from '@app/lib/i18n/languages';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { queryClient } from '@queries/client';
import { QueryClientProvider } from '@tanstack/solid-query';
import { Button } from '@ui';
import { createSignal, Show } from 'solid-js';
import { render } from 'solid-js/web';

const asked = new URLSearchParams(location.search).get('lang');
setInterfaceLanguage(isLanguage(asked) ? asked : 'en');

const OWNER = 'macro|owner@example.com';
const nothing = () => null;

const slots: RoutineDetailSlots = {
  PromptEditor: (props) => <p>{props.initialValue}</p>,
  ExecutionPicker: nothing,
  Triggers: nothing,
  Apps: nothing,
  ConnectApp: nothing,
  BotDetails: nothing,
  MixedBotNotice: nothing,
  DraftLine: nothing,
  createConnectedApps: () => () => new Set<string>(),
  createChatMetadata: () => () => ({ status: 'unavailable' }),
  createAgentMetadata: () => () => ({ status: 'unavailable' }),
};

/** New routine, saving the reviewed draft as its page's Create does. */
function NewRoutine(props: { onCreated(id: string): void }) {
  const creator = createRoutineCreatorSource();
  const [draft, setDraft] = createSignal<ScheduleDraft>();
  const taskPlan = createTaskPlan({
    preview: previewTaskPlan,
    draft: async (task, plan, left) =>
      composeRoutine(
        planDraftRequest(task, plan) ?? task,
        {
          timezone: 'UTC',
          defaultModel: 'test-model',
          decisions: true,
          codeSteps: true,
        },
        left
      ),
    onDrafted: (next) => setDraft({ ...next, enabled: false }),
  });
  const planOnScreen = () => {
    const state = taskPlan.state();
    return state.t === 'idle' ? undefined : state;
  };
  return (
    <Show
      when={draft()}
      fallback={
        <RoutineCreatorView
          templates={[]}
          describe={
            <RoutineDescribe
              onDescribe={async () => undefined}
              onPreview={taskPlan.preview}
              initialValue={taskPlan.leftTask()}
            />
          }
          drafting={
            <Show when={planOnScreen()}>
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
          }
          onTemplate={() => {}}
          onStartFresh={() => {}}
          onClose={() => {}}
        />
      }
    >
      {(reviewed) => (
        <Button
          onClick={async () =>
            props.onCreated(await creator.create(reviewed()))
          }
        >
          Save {reviewed().name}
        </Button>
      )}
    </Show>
  );
}

function RoutinePage(props: { id: string }) {
  const [opened, setOpened] = createSignal('');
  const source = createRoutineDetailSource(
    () => props.id,
    () => OWNER,
    { onError: () => {}, onDuplicated: () => {} }
  );
  return (
    <>
      <div class="h-[600px]">
        <RoutineDetailView
          source={source}
          flowApi={flowId ? routineFlowApi : undefined}
          userId={() => OWNER}
          defaultModel="test-model"
          decisionsEnabled
          slots={slots}
          onRename={() => {}}
          onBack={() => {}}
          onDelete={() => {}}
          onCopyPrompt={async () => {}}
          onOpenRoutine={() => {}}
          onOpenRun={(run) => setOpened(run.id)}
        />
      </div>
      {/* The app hears of a run's end over its websocket. */}
      <Button onClick={() => source.refreshHistory()}>Run ended</Button>
      <output data-testid="opened-run">{opened()}</output>
    </>
  );
}

// A fixture URL may select only the synthetic routine in the browser spec.
const flowId = new URLSearchParams(location.search).has('flow')
  ? '11223344-5566-4777-8000-000000000000'
  : undefined;

function RoutineTaskPlanFixture() {
  document.documentElement.dataset.touchDevice = String(isTouchDevice());
  const [created, setCreated] = createSignal<string | undefined>(flowId);
  return (
    <QueryClientProvider client={queryClient}>
      <main class="min-h-screen bg-panel p-2 text-ink">
        <Show
          when={created()}
          fallback={
            <div class="mx-auto max-w-2xl rounded-xl border border-edge-muted bg-surface">
              <NewRoutine onCreated={setCreated} />
            </div>
          }
        >
          {(id) => <RoutinePage id={id()} />}
        </Show>
      </main>
    </QueryClientProvider>
  );
}

const root = document.getElementById('root');
if (!root) throw new Error('Missing fixture root');
render(() => <RoutineTaskPlanFixture />, root);
