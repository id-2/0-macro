import { t } from '@app/lib/i18n';
import { thrownResultErrorHasCode } from '@core/util/result';
import { type Accessor, createEffect, createSignal, on } from 'solid-js';
import type { RoutineDetailSource } from '../context/routine-sources';
import { isClaimActive } from '../core/claim';
import type { ScheduleDraft } from '../core/draft';
import { awaitsDryRun } from '../core/routine';
import {
  formatDateTime,
  validateRoutineApps,
  validateRoutineDraft,
} from '../core/routine-draft';
import { assignedOutputs, withAssignedOutputs } from '../core/routine-steps';
import { hasOnlyScheduledTriggers } from '../core/routine-triggers';
import { createRoutineAutosave } from './routine-autosave';

export class RoutineConflictError extends Error {
  constructor() {
    super(t('routinesUi.thisRoutineChangedElsewhereReloadTheLatest'));
  }
}
export function createRoutineDetail(
  source: RoutineDetailSource,
  options: {
    userId: Accessor<string | undefined>;
    connectedApps: Accessor<ReadonlySet<string> | undefined>;
    onRename(name: string): void;
  }
) {
  const schedule = source.routine;
  const isOwned = () => schedule()?.ownerId === options.userId();
  const editableTrigger = () => Boolean(schedule());
  const isRunning = () => isClaimActive(schedule()?.claimedAt);
  const isActive = () => schedule()?.enabled ?? false;
  const isBlocked = () => Boolean(schedule()?.blockReasons?.length);
  const [state, setRawState] = createSignal<ScheduleDraft | undefined>();
  const [editorVersion, setEditorVersion] = createSignal(0);
  let baselineRevision = 0;
  let baselineKey = '';

  const isCompleted = () =>
    hasOnlyScheduledTriggers(state()?.triggers) &&
    !schedule()?.nextRunAt &&
    !isRunning();

  const formError = () => {
    const draft = state();
    if (!draft) return null;
    return (
      validateRoutineDraft(draft) ??
      validateRoutineApps(draft.apps, options.connectedApps())
    );
  };

  const autosave = createRoutineAutosave<ScheduleDraft>(async (draft) => {
    const previous = schedule();
    if (!previous || !editableTrigger()) {
      throw new Error(t('routinesUi.thisRoutineIsNoLongerEditable'));
    }
    // A code upgrade changes the configuration but not its revision.
    if (
      previous.revision >= baselineRevision &&
      previous.configurationKey !== baselineKey
    )
      throw new RoutineConflictError();
    const saved = await source
      .update(draft, baselineRevision)
      .catch((error) => {
        if (thrownResultErrorHasCode(error, 'CONFLICT'))
          throw new RoutineConflictError();
        throw error;
      });
    baselineRevision = saved.revision;
    baselineKey = saved.configurationKey;
    // Saving names steps' outputs; keep those names so a later edit, such
    // as a new step with the same tool before this one, can't move them.
    const outputs = assignedOutputs(
      draft.steps ?? [],
      saved.draft?.steps ?? []
    );
    if (outputs.size)
      setRawState((current) =>
        current?.steps
          ? { ...current, steps: withAssignedOutputs(current.steps, outputs) }
          : current
      );
  });

  function setState(update: (prev: ScheduleDraft) => ScheduleDraft): void {
    const current = state();
    if (!isOwned() || !current || !editableTrigger() || isRunning()) return;
    const next = update(current);
    if (next === current) return;
    setRawState(next);
    if (next.name !== current.name) {
      options.onRename(next.name);
    }
    autosave.queue(formError() ? undefined : next);
  }

  // An edit held back only by an unconnected app saves once it is connected.
  createEffect(
    on(
      formError,
      (error, previous) => {
        const draft = state();
        if (!error && previous && draft && autosave.dirty())
          autosave.queue(draft);
      },
      { defer: true }
    )
  );

  function runNow(): void {
    if (
      !isOwned() ||
      !editableTrigger() ||
      !state() ||
      formError() ||
      autosave.dirty() ||
      autosave.saving() ||
      source.runPending() ||
      isRunning() ||
      isBlocked()
    )
      return;
    source.run();
  }

  function initializeDraft(): void {
    const current = schedule();
    if (!current) return;
    baselineRevision = current.revision;
    baselineKey = current.configurationKey;
    setRawState(current.draft);
    setEditorVersion((version) => version + 1);
    options.onRename(current.name);
  }

  // A server change refreshes clean settings, while a pending edit keeps its
  // original revision so a conflicting remote change cannot be overwritten.
  // A code upgrade rewrites steps without a new revision.
  createEffect(
    on(
      () => [schedule()?.revision, schedule()?.configurationKey] as const,
      ([revision, key]) => {
        if (revision === undefined) return;
        const changed =
          revision > baselineRevision ||
          (revision === baselineRevision && key !== baselineKey);
        if (!state() || (changed && !autosave.dirty() && !autosave.saving()))
          initializeDraft();
      }
    )
  );

  const nextRun = () => {
    if (!isActive() || (isBlocked() && !isRunning()))
      return t('routinesUi.paused');
    const next = schedule()?.nextRunAt;
    if (next) return formatDateTime(next);
    if (isRunning()) return t('routinesUi.runningNow');
    if (isCompleted()) return t('routinesUi.noUpcomingRuns');
    return t('routinesUi.onTheNextMatchingEvent');
  };

  const runDisabled = () => isBlocked() || notReady();
  /** A trial works while the routine waits for one, and for no other reason. */
  const dryRunDisabled = () =>
    notReady() ||
    Boolean(source.dryRunPending?.()) ||
    Boolean(
      schedule()?.blockReasons?.some((reason) => reason !== 'awaiting_dry_run')
    );
  /** Its owner may switch a blocked routine on: that is only their intent. */
  const notReady = () =>
    !isOwned() ||
    source.runPending() ||
    isRunning() ||
    autosave.dirty() ||
    autosave.saving() ||
    Boolean(formError()) ||
    !state();
  const activationDisabled = () =>
    !isOwned() ||
    source.activationPending() ||
    (!isActive() && (isCompleted() || notReady() || awaitsDryRun(schedule())));

  return {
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
  };
}
