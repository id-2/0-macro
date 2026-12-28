import type {
  HomeSurfaceReport,
  HomeWidgetAction,
  HomeWidgetActionCount,
  HomeWidgetState,
  HomeWidgetTracking,
  HomeWorkspace,
} from '@service-auth/generated/schemas';

/** What the server takes in one report. */
const MAX_WIDGETS = 64;
const MAX_NAMES = 32;
const MAX_COUNT = 1_000;
const APP = /^[a-z0-9_-]{1,64}$/;
/** A view that is opened for one item can carry its id, which has digits. */
const VIEW = /^[a-z][a-z-]{0,63}$/;

/** How often each action was used, one entry per widget and action. */
export type ActionTally = readonly HomeWidgetActionCount[];

export const addAction = (
  tally: ActionTally,
  widget: string,
  action: HomeWidgetAction,
  times = 1
): ActionTally => {
  const same = (used: HomeWidgetActionCount) =>
    used.widget === widget && used.action === action;
  const count = Math.min(
    (tally.find(same)?.count ?? 0) + times,
    MAX_COUNT
  );
  return [
    ...tally.filter((used) => !same(used)),
    { widget, action, count },
  ];
};

/** Puts the counts of a report that failed back among the newer ones. */
export const mergeTallies = (a: ActionTally, b: ActionTally): ActionTally =>
  b.reduce(
    (tally, used) => addAction(tally, used.widget, used.action, used.count),
    a
  );

const names = (values: Iterable<string>, allowed: RegExp): string[] =>
  [...new Set(values)]
    .filter((value) => allowed.test(value))
    .sort()
    .slice(0, MAX_NAMES);

/** The kinds of view and the apps, as names only. */
export const workspaceNames = (
  views: Iterable<string>,
  connectedApps: Iterable<string>
): HomeWorkspace => ({
  views: names(views, VIEW),
  connectedApps: names(connectedApps, APP),
});

/**
 * What Home tells the server about itself. Actions and the workspace are left
 * out unless the person let them be remembered; the server drops them too.
 */
export function surfaceReport(seen: {
  surface: HomeSurfaceReport['surface'];
  /** Widgets on Home, first to last. */
  shown: readonly string[];
  states: Readonly<Record<string, HomeWidgetState | undefined>>;
  tally: ActionTally;
  workspace: () => HomeWorkspace;
  tracking: HomeWidgetTracking;
}): HomeSurfaceReport {
  return {
    surface: seen.surface,
    widgets: seen.shown.slice(0, MAX_WIDGETS).map((id) => {
      const state = seen.states[id];
      return state ? { id, state } : { id };
    }),
    actions: seen.tracking.actions ? [...seen.tally] : [],
    ...(seen.tracking.workspace ? { workspace: seen.workspace() } : {}),
  };
}
