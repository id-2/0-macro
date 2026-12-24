import {
  createContext,
  createEffect,
  createSignal,
  type JSX,
  on,
  useContext,
} from 'solid-js';
import type { StateValue } from './view';

export function normalizeStateKey(key: string): string {
  return key.startsWith('$') ? key.slice(1) : key;
}

function normalizeStateMap(
  source: Readonly<Record<string, StateValue>> | undefined
): Record<string, StateValue> {
  if (!source) return {};
  const next: Record<string, StateValue> = {};
  for (const [key, value] of Object.entries(source)) {
    next[normalizeStateKey(key)] = value;
  }
  return next;
}

export type ViewStateApi = {
  get: (key: string) => StateValue | undefined;
  getString: (key: string) => string | undefined;
  getNumber: (key: string) => number | undefined;
  getBoolean: (key: string) => boolean | undefined;
  set: (key: string, value: StateValue) => void;
  reset: () => void;
  snapshot: () => Readonly<Record<string, StateValue>>;
};

export const ViewStateContext = createContext<ViewStateApi>();

export function useViewState(): ViewStateApi | undefined {
  return useContext(ViewStateContext);
}

/**
 * Reactive declarative `$state` store scoped to one composed view. Controls
 * read and update normalized keys (`$seats` and `seats` share one slot), and
 * `reset()` restores the view's initial state map.
 */
export function ViewStateProvider(props: {
  initial?: Readonly<Record<string, StateValue>>;
  children: JSX.Element;
}): JSX.Element {
  const [state, setState] = createSignal<Record<string, StateValue>>(
    normalizeStateMap(props.initial)
  );

  createEffect(
    on(
      () => props.initial,
      (initial) => {
        setState(normalizeStateMap(initial));
      },
      { defer: true }
    )
  );

  const get = (key: string): StateValue | undefined =>
    state()[normalizeStateKey(key)];

  const api: ViewStateApi = {
    get,
    getString: (key) => {
      const value = get(key);
      return typeof value === 'string' ? value : undefined;
    },
    getNumber: (key) => {
      const value = get(key);
      return typeof value === 'number' && Number.isFinite(value)
        ? value
        : undefined;
    },
    getBoolean: (key) => {
      const value = get(key);
      return typeof value === 'boolean' ? value : undefined;
    },
    set: (key, value) => {
      const normalized = normalizeStateKey(key);
      setState((current) => ({ ...current, [normalized]: value }));
    },
    reset: () => {
      setState(normalizeStateMap(props.initial));
    },
    snapshot: () => state(),
  };

  return (
    <ViewStateContext.Provider value={api}>
      {props.children}
    </ViewStateContext.Provider>
  );
}
