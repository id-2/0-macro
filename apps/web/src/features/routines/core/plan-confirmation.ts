import type { MachineDef, Transition } from '@rox-one/machine';
import type { RoutinePlan } from '@service-scheduled-action/generated/schemas';
import { match } from 'ts-pattern';
import type { HistoryRecord, HistoryResource } from './history';
import { type RunOutcome, runOutcome } from './step-history';

/** How the server answered a confirmation. */
export type ConfirmAnswer =
  | { kind: 'started'; resource?: HistoryResource }
  /**
   * Nothing started: the routine changed or was switched on, it is running,
   * or this confirmation started a run before.
   */
  | { kind: 'conflict' }
  /** No answer, so the run may have started. */
  | { kind: 'unanswered' }
  /** Nothing started; `message` says why where the server did. */
  | { kind: 'refused'; message?: string };

export type PlanProblem = Extract<
  ConfirmAnswer,
  { kind: 'unanswered' | 'refused' }
>;

/** A plan on screen, and the routine's configuration when it was asked for. */
export type ShownPlan = {
  readonly plan: RoutinePlan;
  readonly configurationKey: string;
};

/**
 * Reviewing a routine's plan and confirming the version shown, once.
 *
 * Lifecycle:  closed → loading → reviewing → starting → started
 *
 * A plan carries the id its confirmation runs under. Trying again after an
 * unanswered or refused confirmation keeps the plan, and so the id, which the
 * server starts at most one run for; only reviewing again gets a new one.
 */
export type PlanConfirmationState =
  | { readonly t: 'closed'; readonly notice?: 'load_failed' | 'conflict' }
  | { readonly t: 'loading'; readonly configurationKey: string }
  | {
      readonly t: 'reviewing';
      readonly shown: ShownPlan;
      readonly problem?: PlanProblem;
    }
  | { readonly t: 'starting'; readonly shown: ShownPlan }
  | { readonly t: 'started'; readonly resource?: HistoryResource };

export type PlanConfirmationEvent =
  | { readonly t: 'review'; readonly configurationKey: string }
  | { readonly t: 'loaded'; readonly plan: RoutinePlan }
  | { readonly t: 'load-failed' }
  /** Confirm what is shown; `configurationKey` is the routine's now. */
  | { readonly t: 'confirm'; readonly configurationKey: string }
  | { readonly t: 'answered'; readonly answer: ConfirmAnswer }
  | { readonly t: 'close' };

type Result = Transition<PlanConfirmationState, never> | undefined;

const reviewing = (event: PlanConfirmationEvent): Result =>
  event.t === 'review'
    ? { state: { t: 'loading', configurationKey: event.configurationKey } }
    : undefined;

export const PLAN_CONFIRMATION_MACHINE: MachineDef<
  PlanConfirmationState,
  PlanConfirmationEvent
> = {
  closed: { on: (_state, event) => reviewing(event) },
  loading: {
    on: ({ configurationKey }, event) =>
      match(event)
        .returnType<Result>()
        .with({ t: 'loaded' }, ({ plan }) => ({
          state: { t: 'reviewing', shown: { plan, configurationKey } },
        }))
        .with({ t: 'load-failed' }, () => ({
          state: { t: 'closed', notice: 'load_failed' },
        }))
        .with({ t: 'close' }, () => ({ state: { t: 'closed' } }))
        .otherwise(() => undefined),
  },
  reviewing: {
    on: ({ shown }, event) => {
      if (event.t === 'close') return { state: { t: 'closed' } };
      if (event.t !== 'confirm') return reviewing(event);
      return event.configurationKey === shown.configurationKey
        ? { state: { t: 'starting', shown } }
        : undefined;
    },
  },
  // A sent confirmation can't be taken back, so only its answer leaves here.
  starting: {
    on: ({ shown }, event) =>
      event.t === 'answered'
        ? match(event.answer)
            .returnType<Result>()
            .with({ kind: 'started' }, ({ resource }) => ({
              state: { t: 'started', resource },
            }))
            .with({ kind: 'conflict' }, () => ({
              state: { t: 'closed', notice: 'conflict' },
            }))
            .with({ kind: 'unanswered' }, { kind: 'refused' }, (problem) => ({
              state: { t: 'reviewing', shown, problem },
            }))
            .exhaustive()
        : undefined,
  },
  started: { on: (_state, event) => reviewing(event) },
};

/**
 * How the confirmed run is going, by its record in the routine's history.
 * One whose record hasn't arrived is still running. Undefined when the server
 * didn't name the run, so nothing here can follow it.
 */
export function confirmedRun(
  history: readonly HistoryRecord[],
  resource: HistoryResource | undefined
): { outcome: RunOutcome; record?: HistoryRecord } | undefined {
  if (!resource) return undefined;
  const record = history.find(
    (item) =>
      item.resource?.id === resource.id && item.resource.type === resource.type
  );
  return { outcome: record ? runOutcome(record) : 'running', record };
}
