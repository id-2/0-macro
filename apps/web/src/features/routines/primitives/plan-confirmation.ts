import { fireAndForget } from '@core/util/fireAndForget';
import { createSolidMachine } from '@rox-one/machine/solid';
import type {
  ConfirmRoutinePlan,
  RoutinePlan,
} from '@service-scheduled-action/generated/schemas';
import type { Accessor } from 'solid-js';
import type { HistoryRecord } from '../core/history';
import {
  type ConfirmAnswer,
  confirmedRun,
  PLAN_CONFIRMATION_MACHINE,
  type PlanConfirmationEvent,
  type PlanConfirmationState,
} from '../core/plan-confirmation';

/** Reviews a routine's plan and runs the version confirmed, on its page. */
export function createPlanConfirmation(options: {
  /** The routine's configuration now, as `RoutineSnapshot.configurationKey`. */
  configurationKey: Accessor<string | undefined>;
  history: Accessor<readonly HistoryRecord[]>;
  load(): Promise<RoutinePlan | undefined>;
  confirm(confirmation: ConfirmRoutinePlan): Promise<ConfirmAnswer>;
}) {
  const machine = createSolidMachine<
    PlanConfirmationState,
    PlanConfirmationEvent
  >({
    initial: { t: 'closed' },
    def: PLAN_CONFIRMATION_MACHINE,
    scopes: {
      loading: (_state, dispatch) => {
        let stale = false;
        const load = async () => {
          const plan = await options.load();
          if (!stale)
            dispatch(plan ? { t: 'loaded', plan } : { t: 'load-failed' });
        };
        fireAndForget(load(), 'routines');
        return () => {
          stale = true;
        };
      },
      starting: ({ shown: { plan } }, dispatch) => {
        let stale = false;
        const confirm = async () => {
          const answer = await options.confirm({
            version: plan.version,
            confirmation_id: plan.confirmation_id,
          });
          if (!stale) dispatch({ t: 'answered', answer });
        };
        fireAndForget(confirm(), 'routines');
        return () => {
          stale = true;
        };
      },
    },
  });
  const withKey = (t: 'review' | 'confirm') => {
    const configurationKey = options.configurationKey();
    if (configurationKey !== undefined)
      machine.dispatch({ t, configurationKey });
  };

  return {
    state: machine.state,
    /** The plan shown is no longer the routine's. */
    outdated: () => {
      const reviewing = machine.matches('reviewing');
      return (
        reviewing !== undefined &&
        reviewing.shown.configurationKey !== options.configurationKey()
      );
    },
    /** The run a confirmation started, as the routine's history has it. */
    run: () => {
      const started = machine.matches('started');
      return started && confirmedRun(options.history(), started.resource);
    },
    review: () => withKey('review'),
    confirm: () => withKey('confirm'),
    close: () => machine.dispatch({ t: 'close' }),
  };
}
