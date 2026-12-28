import { t } from '@app/lib/i18n';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { getDisplayName } from '@core/user/displayName';
import { tryRoxId } from '@core/user/roxId';
import { fireAndForget } from '@core/util/fireAndForget';
import { formatDateAndTime } from '@entity';
import ShareIcon from '@icon/share.svg';
import ArrowUpRightIcon from '@icon/system/regular/arrow-up-right.svg';
import CopyIcon from '@icon/system/regular/copy.svg';
import DotsIcon from '@icon/system/regular/dots-three.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import TrashIcon from '@icon/system/regular/trash-simple.svg';
import { Button, cn, Dropdown, ToggleSwitch, Tooltip } from '@ui';
import type { ComponentProps } from 'solid-js';
import {
  type Accessor,
  createSignal,
  type JSX,
  lazy,
  Show,
  Suspense,
} from 'solid-js';
import { RoutineBlockNotice } from '../components/routine-block-notice';
import { CodeReviewNotice } from '../components/routine-code-review';
import { RoutineDryRun } from '../components/routine-dry-run';
import { RoutineEditor } from '../components/routine-editor';
import { RoutinePlanPanel } from '../components/routine-plan';
import { RoutineRunButton } from '../components/routine-run-button';
import { RoutineSponsorshipConsent } from '../components/routine-schedule-settings';
import { RoutineDetailSkeleton } from '../components/routine-skeletons';
import {
  RoutineSubRoutines,
  type SubRoutineItem,
} from '../components/routine-sub-routines';
import type { RoutineDetailSlots } from '../context/routine-slots';
import type { RoutineDetailSource } from '../context/routine-sources';
import { isClaimActive } from '../core/claim';
import { agentsBesideOtherWork } from '../core/dry-run';
import type { HistoryRecord, HistoryResource } from '../core/history';
import {
  awaitsDryRun,
  isFinished,
  type RoutineSnapshot,
} from '../core/routine';
import {
  createEmptyDraft,
  draftPrompt,
  draftSteps,
  getErrorMessage,
  withDraftSteps,
} from '../core/routine-draft';
import {
  describeTrigger,
  summarizeTriggerLabels,
} from '../core/routine-triggers';
import { type RunItem, runStartLine } from '../core/run-start';
import { formatRunTime } from '../core/run-time';
import { describeHistoryStep, stepsForRun } from '../core/step-history';
import { hasPlanSteps } from '../core/task-plan';
import { createPlanConfirmation } from '../primitives/plan-confirmation';
import {
  createRoutineDetail,
  RoutineConflictError,
} from '../primitives/routine-detail';
import type { RoutineFlowApi } from '../queries/routine-flow';
import { RoutineHistory } from './routine-history';
import { routineSections } from './routine-sections';

const FlowBoard = lazy(() => import('../flow/routine-board'));

/** When the latest run started: its time today, else its day. */
function lastRunTime(records: readonly HistoryRecord[]): string | undefined {
  const latest = records
    .map((record) => (record.startedAt ? new Date(record.startedAt) : null))
    .filter(
      (date): date is Date => date !== null && !Number.isNaN(date.getTime())
    )
    .sort((a, b) => b.getTime() - a.getTime())[0];
  if (!latest) return undefined;
  return formatRunTime(latest);
}

/** Whether the routine's edits have reached the server, and if not, why. */
function SaveState(props: {
  saving: boolean;
  failed: boolean;
  /** Why edits are held back from saving. */
  invalid?: string;
}) {
  const label = () =>
    props.failed
      ? t('routinesUi.notSaved')
      : props.invalid
        ? t('routinesUi.notSavedFixTheRoutine')
        : props.saving
          ? t('routinesUi.saving')
          : t('routinesUi.saved');
  return (
    <span
      title={props.invalid}
      class={cn(
        // On a phone the header is outside the routine's container.
        'px-1.5 text-xs @max-[600px]/routine:hidden max-[600px]:hidden',
        props.failed || props.invalid ? 'text-failure' : 'text-ink-extra-muted'
      )}
    >
      <span aria-hidden="true">{label()}</span>
      {/* Screen readers hear where saving settled, not every keystroke. */}
      <span role="status" class="sr-only">
        {props.saving ? '' : label()}
      </span>
    </span>
  );
}

/** What a routine's runs created, as its page lists them, newest first. */
function subRoutineItems(
  children: readonly RoutineSnapshot[],
  finished: boolean
): SubRoutineItem[] {
  const state = (child: RoutineSnapshot): SubRoutineItem['state'] => {
    if (finished) return 'finished';
    if (isClaimActive(child.claimedAt)) return 'running';
    return child.enabled ? 'active' : 'paused';
  };
  return children
    .filter((child) => isFinished(child) === finished)
    .toSorted((a, b) => Date.parse(b.createdAt) - Date.parse(a.createdAt))
    .map((child) => {
      const labels = (child.draft?.triggers ?? []).map(describeTrigger);
      return {
        id: child.id,
        name: child.name,
        when: summarizeTriggerLabels(labels),
        whenDetails: labels.join('\n'),
        state: state(child),
      };
    });
}

export function RoutineDetailView(props: {
  source: RoutineDetailSource;
  flowApi?: RoutineFlowApi;
  mobileHeader?: ComponentProps<typeof RoutineEditor>['mobileHeader'];
  userId: Accessor<string | undefined>;
  defaultModel: string;
  /** Decisions are answered by the classifier behind trigger conditions. */
  decisionsEnabled: boolean;
  slots: RoutineDetailSlots;
  initialTab?: 'settings' | 'history';
  onRename(name: string): void;
  onBack(): void;
  onDelete(): void;
  onCopyPrompt(prompt: string): Promise<void | boolean>;
  onShare?(): void;
  appearanceMenu?: JSX.Element;
  /** Makes the top bar's routine icon a control, e.g. to change it. */
  identityIcon?: (icon: JSX.Element) => JSX.Element;
  /** Opens an agent conversation about this routine. */
  onCompose?(): void;
  /** Opens an agent conversation with this routine attached, to ask about it. */
  onAskMacro?(): void;
  onOpenTemplate?(templateId: string): void;
  /** Opens another routine: one this routine created, or its creator. */
  onOpenRoutine(id: string): void;
  onOpenRun(resource: HistoryResource, newSplit: boolean): void;
  /** Opens the item an event run was about. */
  onOpenItem?(item: RunItem, newSplit: boolean): void;
}) {
  const connectedApps = props.slots.createConnectedApps();
  const {
    schedule,
    state,
    setState,
    isOwned,
    isRunning,
    isActive,
    editorVersion,
    formError,
    autosave,
    initializeDraft,
    nextRun,
    runDisabled,
    dryRunDisabled,
    activationDisabled,
    runNow,
  } = createRoutineDetail(props.source, {
    userId: props.userId,
    connectedApps,
    onRename: (name) => props.onRename(name),
  });
  const [tab, setTab] = createSignal<'settings' | 'flow' | 'history'>(
    props.initialTab ?? 'settings'
  );
  const [runOnBoard, setRunOnBoard] = createSignal<{
    scheduleId: string;
    record: HistoryRecord;
  }>();
  const hasFlow = () =>
    Boolean(isOwned() && props.flowApi && schedule()?.draft);
  const activeTab = () => (tab() === 'flow' && !hasFlow() ? 'settings' : tab());
  // Keep the editor on its current snapshot until a permutation has been
  // saved and the detail query has been refreshed.
  const [ordering, setOrdering] = createSignal(false);
  let boardHost: HTMLDivElement | undefined;
  function openStep(index: number) {
    const panel = boardHost?.closest('[data-routine-owner]');
    const draft = state();
    // A nested sub-routine inserts its own StepCards between root cards.
    // A pending list edit can also reorder the draft relative to the saved board.
    const id =
      draft && !autosave.dirty() && !autosave.saving()
        ? draftSteps(draft)[index]?.id
        : undefined;
    setTab('settings');
    requestAnimationFrame(() => {
      if (!panel?.isConnected || activeTab() !== 'settings') return;
      const target = id
        ? Array.from(
            panel.querySelectorAll<HTMLElement>('[data-routine-step]')
          ).find((el) => el.dataset.routineStep === id)
        : undefined;
      const focus =
        target && !target.closest('[inert]')
          ? target
          : panel.querySelector<HTMLElement>(
              '[role="tab"][aria-selected="true"]'
            );
      focus?.focus({ preventScroll: true });
      target?.scrollIntoView({ block: 'nearest' });
    });
  }
  function showRun(record: HistoryRecord) {
    const current = schedule();
    if (!current || !hasFlow() || record.revision === undefined) return;
    setRunOnBoard({ scheduleId: current.id, record });
    setTab('flow');
    // The originating history button unmounts when Kobalte switches panels.
    requestAnimationFrame(() => {
      if (activeTab() === 'flow' && boardHost?.isConnected)
        boardHost.focus({ preventScroll: true });
    });
  }
  const flowPanel = () => (
    <Show when={props.flowApi}>
      {(api) => (
        <Show when={schedule()}>
          {(routine) => {
            const saved = () => routine().draft;
            const steps = () => {
              const draft = saved();
              return draft ? draftSteps(draft) : [];
            };
            return (
              <div
                class="flex min-h-0 flex-1 flex-col focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-accent"
                ref={boardHost}
                tabIndex={-1}
                role="group"
                aria-label={t('routinesUi.flowBoard')}
              >
                <Suspense
                  fallback={<p role="status">{t('routinesUi.flowLoading')}</p>}
                >
                  <FlowBoard
                    api={api()}
                    scheduleId={routine().id}
                    revision={routine().revision}
                    steps={steps()}
                    invalid={formError()}
                    busy={autosave.saving() || autosave.dirty() || isRunning()}
                    enabled={isActive()}
                    trialSupported={
                      !!routine().bot &&
                      steps().length === 1 &&
                      steps()[0]?.kind === 'agent'
                    }
                    trialDisabled={dryRunDisabled() || paymentMissing()}
                    history={props.source.history()}
                    chosen={
                      runOnBoard()?.scheduleId === routine().id
                        ? runOnBoard()?.record
                        : undefined
                    }
                    onCurrent={() => setRunOnBoard(undefined)}
                    onOrdering={setOrdering}
                    onStep={openStep}
                    onHistory={() => setTab('history')}
                    onResult={(run) => {
                      if (run.resource) props.onOpenRun(run.resource, false);
                    }}
                    refreshHistory={() => props.source.refreshHistory()}
                  />
                </Suspense>
              </div>
            );
          }}
        </Show>
      )}
    </Show>
  );
  const plan = createPlanConfirmation({
    configurationKey: () => schedule()?.configurationKey,
    history: () => props.source.history(),
    load: async () => await props.source.loadPlan?.(),
    confirm: async (confirmation) =>
      (await props.source.confirmPlan?.(confirmation)) ?? { kind: 'refused' },
  });
  /** Only a routine that is off, of the two steps a plan has, is confirmed. */
  const showsPlan = () =>
    isOwned() &&
    !isActive() &&
    Boolean(props.source.loadPlan) &&
    hasPlanSteps(schedule()?.draft);
  let paymentConsent: HTMLElement | undefined;
  /** Every paid run is refused until its payer agrees. */
  const paymentMissing = () => {
    const view = props.source.sponsorship?.();
    return Boolean(
      view?.requiresPaidSponsorship && view.status !== 'confirmed'
    );
  };
  const showPayment = () => {
    paymentConsent?.scrollIntoView({ block: 'center' });
    paymentConsent?.focus({ preventScroll: true });
  };
  const back = () => props.onBack();
  const prompt = () => {
    const draft = state();
    return draft ? draftPrompt(draft) : '';
  };
  const copyPrompt = async () => {
    if (!prompt()) return false;
    return props.onCopyPrompt(prompt());
  };
  /** Agents that keep a routine of no bot from having a trial. */
  const mixedAgents = () =>
    schedule()?.bot ? [] : agentsBesideOtherWork(schedule()?.draft);
  /** Why the Enabled switch can't change right now. */
  const activationHint = () => {
    if (!activationDisabled() || !isOwned()) return undefined;
    if (isRunning()) return t('routinesUi.waitForTheCurrentRunToFinish');
    if (nextRun() === t('routinesUi.noUpcomingRuns'))
      return t('routinesUi.updateTheScheduleBeforeTurningItOn');
    if (awaitsDryRun(schedule())) return t('routinesList.dryRunFirst');
    return t('routinesUi.fixTheRoutineBeforeTurningItOn');
  };
  return (
    <Show
      when={schedule()}
      fallback={
        <Show
          when={!props.source.loading() || props.source.error()}
          fallback={<RoutineDetailSkeleton />}
        >
          <div class="flex size-full flex-col items-center justify-center gap-2 p-3 text-center text-sm text-ink-muted">
            <Show
              when={props.source.error()}
              fallback={t('routinesUi.routineNotFound')}
            >
              {t('routinesUi.unableToLoadRoutinePleaseTryAgain')}
            </Show>
          </div>
        </Show>
      }
    >
      {(routine) => (
        <RoutineEditor
          mobile={isTouchDevice()}
          mobileHeader={props.mobileHeader}
          appearance={routine().appearance}
          off={!isActive()}
          identityIcon={props.identityIcon}
          {...routineSections({
            draft: state,
            onChange: setState,
            withSteps: withDraftSteps,
            version: editorVersion,
            slots: props.slots,
            defaultModel: props.defaultModel,
            decisionsEnabled: props.decisionsEnabled,
            connected: connectedApps,
            runsAs: () =>
              routine().ownerId === props.userId()
                ? t('routinesUi.you')
                : getDisplayName(tryRoxId(routine().ownerId)) ||
                  t('routinesUi.owner'),
            runsAsDescription: t('routinesUi.stepsAndAiActWithTheOwner'),
            unusableItems: props.source.unusableItems,
            unsupported: (
              <p class="text-sm text-ink-muted">
                {t('routinesUi.thisRoutineHasAnUnsupportedTaskConfiguration')}
              </p>
            ),
          })}
          draft={
            state() ?? {
              ...createEmptyDraft(props.defaultModel),
              name: routine().name,
            }
          }
          onChange={setState}
          disabled={ordering() || !isOwned() || isRunning() || !state()}
          tab={isOwned() ? activeTab() : 'settings'}
          flow={hasFlow() ? flowPanel : undefined}
          showHistory={isOwned()}
          onTab={(value) => {
            if (ordering()) return;
            setRunOnBoard(undefined);
            setTab(value);
          }}
          onBack={back}
          runCount={props.source.history().length}
          headerActions={
            isOwned() && (
              <>
                <Show when={state()}>
                  <SaveState
                    saving={
                      autosave.saving() || (autosave.dirty() && !formError())
                    }
                    failed={Boolean(autosave.error())}
                    invalid={
                      autosave.dirty() && !autosave.saving()
                        ? (formError() ?? undefined)
                        : undefined
                    }
                  />
                </Show>
                <Show when={activeTab() !== 'flow'}>
                  <RoutineRunButton
                    enabled={isActive()}
                    runDisabled={ordering() || runDisabled()}
                    activationDisabled={ordering() || activationDisabled()}
                    copyDisabled={!prompt()}
                    onRun={runNow}
                    onEnabled={(enabled) => props.source.setEnabled(enabled)}
                    onCopyPrompt={copyPrompt}
                  />
                </Show>
              </>
            )
          }
          actions={
            isOwned() && (
              <Dropdown placement="bottom-start">
                <Dropdown.Trigger
                  variant="ghost"
                  size="icon-sm"
                  aria-label={t('routinesUi.routineActions')}
                >
                  <DotsIcon class="size-4" />
                </Dropdown.Trigger>
                <Dropdown.Content portalScope="local">
                  <Dropdown.Group>
                    <Show when={props.onAskMacro}>
                      {(ask) => (
                        <Dropdown.Item onSelect={() => ask()()}>
                          <SparkleIcon class="size-4" />
                          {t('entityActions.askMacro')}
                        </Dropdown.Item>
                      )}
                    </Show>
                    {props.appearanceMenu}
                    <Dropdown.Item
                      disabled={!state() || props.source.duplicationPending()}
                      onSelect={() => props.source.duplicate()}
                    >
                      <CopyIcon class="size-4" />
                      {t('routinesUi.duplicate')}
                    </Dropdown.Item>
                    <Show when={props.onShare}>
                      <Dropdown.Item onSelect={props.onShare}>
                        <ShareIcon class="size-4" />
                        {t('routinesUi.share')}
                      </Dropdown.Item>
                    </Show>
                    <Show when={routine().parent}>
                      <Dropdown.Item
                        disabled={props.source.keepAsOwnPending()}
                        onSelect={() => props.source.keepAsOwn()}
                      >
                        <ArrowUpRightIcon class="size-4" />
                        {t('subRoutines.keep')}
                      </Dropdown.Item>
                    </Show>
                  </Dropdown.Group>
                  <Dropdown.Separator />
                  <Dropdown.Group>
                    <Dropdown.Item
                      class="text-failure-ink data-highlighted:text-failure-ink"
                      onSelect={props.onDelete}
                    >
                      <TrashIcon class="size-4" />
                      {t('routinesUi.delete')}
                    </Dropdown.Item>
                  </Dropdown.Group>
                </Dropdown.Content>
              </Dropdown>
            )
          }
          nextRun={nextRun()}
          metaAction={
            isOwned() && (
              <Show when={props.onCompose}>
                {(compose) => (
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => compose()()}
                  >
                    <SparkleIcon class="size-3.5" />
                    {t('routinesUi.composeWithAgent')}
                  </Button>
                )}
              </Show>
            )
          }
          meta={
            <>
              <Tooltip
                label={activationHint() ?? ''}
                disabled={!activationHint()}
              >
                <ToggleSwitch
                  class="flex-row-reverse"
                  label={t('routinesUi.enabled')}
                  labelClass="text-sm font-medium text-ink"
                  checked={isActive()}
                  disabled={ordering() || activationDisabled()}
                  onChange={(enabled) => props.source.setEnabled(enabled)}
                />
              </Tooltip>
              <span>
                {t('routinesUi.ownedBy')}{' '}
                <span class="font-medium text-ink">
                  {routine().ownerId === props.userId()
                    ? t('routinesUi.you')
                    : getDisplayName(tryRoxId(routine().ownerId)) ||
                      t('routinesUi.someone')}
                </span>
              </span>
              <Show when={isOwned() && lastRunTime(props.source.history())}>
                {(at) => (
                  <>
                    <span aria-hidden="true" class="text-ink-extra-muted">
                      ·
                    </span>
                    <span>
                      {t('routinesUi.lastRun')} {at()}
                    </span>
                  </>
                )}
              </Show>
              {/* Touch has no tooltips: say why a control is off. */}
              <Show when={activationHint()}>
                {(hint) => (
                  <span class="hidden basis-full text-xs text-ink-muted touch:block">
                    {hint()}
                  </span>
                )}
              </Show>
              <Show when={routine().parent}>
                {(link) => (
                  <>
                    <span aria-hidden="true" class="text-ink-extra-muted">
                      ·
                    </span>
                    <Show
                      when={props.source.parent()}
                      fallback={<span>{t('subRoutines.createdByGone')}</span>}
                    >
                      {(parent) => (
                        <Button
                          variant="ghost"
                          size="xs"
                          onClick={() => props.onOpenRoutine(link().id)}
                        >
                          {t('subRoutines.createdBy', {
                            name: parent().name,
                          })}
                          <ArrowUpRightIcon class="size-3" />
                        </Button>
                      )}
                    </Show>
                    <Show when={link().pausedByParent && !routine().enabled}>
                      <span class="text-xs text-ink-muted">
                        {t('subRoutines.pausedWithParent')}
                      </span>
                    </Show>
                  </>
                )}
              </Show>
              <Show when={props.onOpenTemplate && routine().templateId}>
                {(templateId) => (
                  <>
                    <span aria-hidden="true" class="text-ink-extra-muted">
                      ·
                    </span>
                    <Button
                      variant="ghost"
                      size="xs"
                      onClick={() => props.onOpenTemplate?.(templateId())}
                    >
                      {t('routinesUi.fromATemplate')}
                      <ArrowUpRightIcon class="size-3" />
                    </Button>
                  </>
                )}
              </Show>
            </>
          }
          created={
            isOwned() &&
            props.source.subRoutines().length > 0 && (
              <RoutineSubRoutines
                active={subRoutineItems(props.source.subRoutines(), false)}
                finished={subRoutineItems(props.source.subRoutines(), true)}
                onOpen={props.onOpenRoutine}
              />
            )
          }
          notice={
            <>
              {/* The trial below says what it waits for itself. */}
              <Show
                when={
                  isOwned() &&
                  (routine().blockReasons ?? []).some(
                    (reason) => reason !== 'awaiting_dry_run'
                  )
                }
              >
                <RoutineBlockNotice
                  reasons={routine().blockReasons ?? []}
                  resumeDisabled={ordering() || activationDisabled()}
                  onResume={() => props.source.setEnabled(true)}
                />
              </Show>
              <Show when={isOwned() && routine().bot}>
                {(bot) => (
                  <>
                    <RoutineDryRun
                      run={props.source.dryRun?.()}
                      required={awaitsDryRun(routine())}
                      enabled={isActive()}
                      DraftLine={props.slots.DraftLine}
                      disabled={ordering() || dryRunDisabled()}
                      onStart={() => props.source.startDryRun?.()}
                      onOpenRun={(id) =>
                        props.onOpenRun({ type: 'agent', id }, false)
                      }
                    />
                    <props.slots.BotDetails
                      routineId={routine().id}
                      bot={bot()}
                      triggers={routine().draft?.triggers ?? []}
                      run={props.source.dryRun?.()}
                    />
                  </>
                )}
              </Show>
              <Show when={showsPlan()}>
                <RoutinePlanPanel
                  state={plan.state()}
                  outdated={plan.outdated()}
                  run={plan.run()}
                  disabled={ordering() || runDisabled()}
                  onShowPayment={paymentMissing() ? showPayment : undefined}
                  onReview={plan.review}
                  onConfirm={plan.confirm}
                  onClose={plan.close}
                  onOpenRun={(resource) => props.onOpenRun(resource, false)}
                  onHistory={() => setTab('history')}
                />
              </Show>
              <Show when={isOwned() && mixedAgents().length > 0}>
                <props.slots.MixedBotNotice agentIds={mixedAgents()} />
              </Show>
              <Show when={isOwned() && props.source.codeReview()}>
                {(review) => (
                  <CodeReviewNotice
                    review={review()}
                    pending={props.source.codeUpdatePending()}
                    onApprove={() =>
                      fireAndForget(
                        props.source.approveCodeUpdate(),
                        'routines'
                      )
                    }
                  />
                )}
              </Show>
              <Show
                when={
                  isOwned() &&
                  props.source.sponsorship?.()?.requiresPaidSponsorship &&
                  props.source.sponsorship?.()
                }
              >
                {(view) => (
                  <RoutineSponsorshipConsent
                    ref={paymentConsent}
                    view={view()}
                    pending={props.source.sponsorshipPending?.() ?? false}
                    onConfirm={(body) =>
                      props.source.confirmSponsorship &&
                      fireAndForget(
                        props.source.confirmSponsorship(body),
                        'routines'
                      )
                    }
                    onRevoke={(body) =>
                      props.source.revokeSponsorship &&
                      fireAndForget(
                        props.source.revokeSponsorship(body),
                        'routines'
                      )
                    }
                  />
                )}
              </Show>
            </>
          }
          feedback={
            <>
              <Show when={autosave.error()}>
                <p role="alert" class="text-sm text-failure">
                  {t('routinesUi.changesNotSaved')}{' '}
                  {getErrorMessage(autosave.error())}
                  <button
                    type="button"
                    class="ml-2 underline"
                    onClick={() => {
                      if (autosave.error() instanceof RoutineConflictError) {
                        autosave.cancel();
                        initializeDraft();
                      } else autosave.retry();
                    }}
                  >
                    {autosave.error() instanceof RoutineConflictError
                      ? t('routinesUi.reloadLatest')
                      : t('routinesUi.retrySave')}
                  </button>
                </p>
              </Show>
              <Show when={formError()}>
                {(message) => (
                  <p role="alert" class="text-sm text-failure">
                    {message()}
                  </p>
                )}
              </Show>
              <Show when={isRunning()}>
                <p class="text-xs text-ink-muted">
                  {t(
                    'routinesUi.runningConfigurationCannotBeChangedWhileRunning'
                  )}
                </p>
              </Show>
            </>
          }
          history={
            <>
              <Show when={props.source.historyError()}>
                <p role="alert" class="px-4 py-3 text-sm text-failure">
                  {t('routinesUi.couldNotLoadRunHistory')}{' '}
                  <button
                    class="underline"
                    onClick={() =>
                      fireAndForget(props.source.refreshHistory(), 'routines')
                    }
                  >
                    {t('routinesUi.retry')}
                  </button>
                </p>
              </Show>
              <RoutineHistory
                records={props.source.history()}
                onCanvas={hasFlow() ? showRun : undefined}
                describeStart={(record) =>
                  record.run &&
                  runStartLine(
                    record.run,
                    record.startedAt,
                    (id) =>
                      id === props.userId()
                        ? 'you'
                        : getDisplayName(tryRoxId(id)) || 'someone',
                    formatDateAndTime
                  )
                }
                onOpenItem={props.onOpenItem}
                onOpenRoutine={props.onOpenRoutine}
                createResultLinks={props.slots.createResultLinks}
                describeStep={(step, record) =>
                  describeHistoryStep(step, stepsForRun(record, routine()))
                }
                isPending={props.source.historyLoading()}
                createChatMetadata={props.slots.createChatMetadata}
                createAgentMetadata={props.slots.createAgentMetadata}
                onOpen={props.onOpenRun}
              />
            </>
          }
        />
      )}
    </Show>
  );
}
