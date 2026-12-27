import type { MachineDef, Transition } from '@rox-one/machine';
import type { RoutinePlan } from '@service-scheduled-action/generated/schemas';
import { match } from 'ts-pattern';
import type { HistoryRecord, HistoryResource } from './history';
import { type RunOutcome, runOutcome } from './step-history';

/**
 * What the server says of a run it started. A plan starts with code, before
 * its agent has a session, so `resource` is usually known only from history.
 */
export type StartedRun = {
  /** The id of its history record. */
  readonly runId?: string;
  readonly resource?: HistoryResource;
};

/** How the server answered a confirmation. */
export type ConfirmAnswer =
  | ({ kind: 'started' } & StartedRun)
  /**
   * Nothing started: the routine changed or was switched on, it is running,
   * or this confirmation started a run before.
   */
  | { kind: 'conflict' }
  /** No answer, so the run may have started. */
  | { kind: 'unanswered' }
  /** Nothing started; `message` says why where the server did. */
  | { kind: 'refused'; message?: string };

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
 * A plan carries the id its confirmation runs under, which the server starts
 * at most one run for. An unanswered confirmation keeps the plan, and so the
 * id. A refused one may have used it up, so the plan has to be reviewed again.
 *
 * `unsettled`: a run of an earlier confirmation may exist, since no answer to
 * it came before its plan was left. A new confirmation could run it twice.
 */
export type PlanConfirmationState =
  | {
      readonly t: 'closed';
      readonly notice?: 'load_failed' | 'conflict' | 'refused';
      /** Why the server refused, where it said. */
      readonly message?: string;
      readonly unsettled?: boolean;
    }
  | {
      readonly t: 'loading';
      readonly configurationKey: string;
      readonly unsettled?: boolean;
    }
  | {
      readonly t: 'reviewing';
      readonly shown: ShownPlan;
      /** No answer came to confirming the plan shown. */
      readonly unanswered?: boolean;
      readonly unsettled?: boolean;
    }
  | { readonly t: 'starting'; readonly shown: ShownPlan }
  | ({ readonly t: 'started' } & StartedRun);

export type PlanConfirmationEvent =
  | { readonly t: 'review'; readonly configurationKey: string }
  | { readonly t: 'loaded'; readonly plan: RoutinePlan }
  | { readonly t: 'load-failed' }
  /** Confirm what is shown; `configurationKey` is the routine's now. */
  | { readonly t: 'confirm'; readonly configurationKey: string }
  | { readonly t: 'answered'; readonly answer: ConfirmAnswer }
  | { readonly t: 'close' };

type Result = Transition<PlanConfirmationState, never> | undefined;

const reviewing = (event: PlanConfirmationEvent, unsettled = false): Result =>
  event.t === 'review'
    ? {
        state: {
          t: 'loading',
          configurationKey: event.configurationKey,
          unsettled,
        },
      }
    : undefined;

export const PLAN_CONFIRMATION_MACHINE: MachineDef<
  PlanConfirmationState,
  PlanConfirmationEvent
> = {
  closed: { on: ({ unsettled }, event) => reviewing(event, unsettled) },
  loading: {
    on: ({ configurationKey, unsettled }, event) =>
      match(event)
        .returnType<Result>()
        .with({ t: 'loaded' }, ({ plan }) => ({
          state: {
            t: 'reviewing',
            shown: { plan, configurationKey },
            unsettled,
          },
        }))
        .with({ t: 'load-failed' }, () => ({
          state: { t: 'closed', notice: 'load_failed', unsettled },
        }))
        .with({ t: 'close' }, () => ({ state: { t: 'closed', unsettled } }))
        .otherwise(() => undefined),
  },
  reviewing: {
    on: ({ shown, unanswered, unsettled: earlier }, event) => {
      const unsettled = unanswered || earlier;
      if (event.t === 'close') return { state: { t: 'closed', unsettled } };
      if (event.t !== 'confirm') return reviewing(event, unsettled);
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
            .with({ kind: 'started' }, ({ runId, resource }) => ({
              state: { t: 'started', runId, resource },
            }))
            .with({ kind: 'conflict' }, () => ({
              state: { t: 'closed', notice: 'conflict' },
            }))
            .with({ kind: 'refused' }, ({ message }) => ({
              state: { t: 'closed', notice: 'refused', message },
            }))
            .with({ kind: 'unanswered' }, () => ({
              state: { t: 'reviewing', shown, unanswered: true },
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
  { runId, resource }: StartedRun
): { outcome: RunOutcome; record?: HistoryRecord } | undefined {
  if (!runId && !resource) return undefined;
  const record = history.find((item) =>
    runId
      ? item.id === runId
      : item.resource?.id === resource?.id &&
        item.resource?.type === resource?.type
  );
  return { outcome: record ? runOutcome(record) : 'running', record };
}
