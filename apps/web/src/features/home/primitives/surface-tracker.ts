import { debounce } from '@core/util/debounce';
import { fireAndForget } from '@core/util/fireAndForget';
import type {
  HomeSurfaceReport,
  HomeWidgetAction,
  HomeWidgetState,
  HomeWidgetTracking,
  HomeWorkspace,
} from '@service-auth/generated/schemas';
import {
  type Accessor,
  createEffect,
  createSignal,
  on,
  onCleanup,
} from 'solid-js';
import { createStore } from 'solid-js/store';
import {
  type ActionTally,
  addAction,
  mergeTallies,
  surfaceReport,
} from '../core/surface-report';

/** Long enough for the lists of a freshly opened Home to answer. */
const REPORT_DELAY = 3_000;

export type HomeSurfaceTracker = {
  /** The widgets on Home, first to last. */
  setShown: (ids: readonly string[]) => void;
  setState: (widget: string, state: HomeWidgetState | undefined) => void;
  count: (widget: string, action: HomeWidgetAction) => void;
};

type Seen = Omit<Parameters<typeof surfaceReport>[0], 'tally'>;

/**
 * Remembers what this surface shows and how its widgets are used, and reports
 * it once things settle. Nothing is reported before the person's choice of
 * what may be remembered is known.
 */
export function createSurfaceTracker(options: {
  surface: HomeSurfaceReport['surface'];
  tracking: Accessor<HomeWidgetTracking | undefined>;
  /** Read only while the person lets it be remembered. */
  workspace: Accessor<HomeWorkspace>;
  /** Whether the server took the report. */
  send: (report: HomeSurfaceReport) => Promise<boolean>;
}): HomeSurfaceTracker {
  const [shown, setShown] = createSignal<readonly string[]>();
  const [states, setStates] = createStore<
    Record<string, HomeWidgetState | undefined>
  >({});

  // Plain values, so leaving Home can report without reading a memo.
  let seen: Seen | undefined;
  let tally: ActionTally = [];
  let lastPlaces: string | undefined;

  const report = async () => {
    schedule.clear();
    if (!seen) return;
    const next = surfaceReport({ ...seen, tally });
    const places = JSON.stringify({ ...next, actions: undefined });
    const counted = next.actions ?? [];
    tally = [];
    if (places === lastPlaces && counted.length === 0) return;
    if (await options.send(next)) lastPlaces = places;
    else tally = mergeTallies(counted, tally);
  };
  const schedule = debounce(
    () => fireAndForget(report(), 'home-surface-report'),
    REPORT_DELAY
  );

  createEffect(
    on(
      () => {
        const tracking = options.tracking();
        const ids = shown();
        if (!tracking || !ids) return undefined;
        const workspace = tracking.workspace ? options.workspace() : undefined;
        return {
          surface: options.surface,
          shown: ids,
          states: { ...states },
          workspace: () => workspace ?? { views: [], connectedApps: [] },
          tracking: { ...tracking },
        };
      },
      (next) => {
        seen = next;
        if (next) schedule();
      }
    )
  );
  onCleanup(() => fireAndForget(report(), 'home-surface-report'));

  return {
    setShown,
    setState: (widget, state) => setStates(widget, state),
    count: (widget, action) => {
      if (seen && !seen.tracking.actions) return;
      tally = addAction(tally, widget, action);
      if (seen) schedule();
    },
  };
}
