import type { HomeWidgetState } from '@service-auth/generated/schemas';
import {
  type Accessor,
  createContext,
  createEffect,
  on,
  type ParentProps,
  useContext,
} from 'solid-js';
import type { HomeSurfaceTracker } from '../primitives/surface-tracker';

const HomeSurfaceContext = createContext<HomeSurfaceTracker>();

export function HomeSurfaceProvider(
  props: ParentProps<{ tracker: HomeSurfaceTracker }>
) {
  return (
    <HomeSurfaceContext.Provider value={props.tracker}>
      {props.children}
    </HomeSurfaceContext.Provider>
  );
}

/** Where a widget says how it is doing and what the person did in it. */
export function useHomeSurface(): HomeSurfaceTracker {
  const tracker = useContext(HomeSurfaceContext);
  if (!tracker) throw new Error('A Home widget is outside HomeSurfaceProvider');
  return tracker;
}

/** Tells the tracker a widget's state; `undefined` while it is loading. */
export function useWidgetState(
  widget: string,
  state: Accessor<HomeWidgetState | undefined>
) {
  const tracker = useHomeSurface();
  createEffect(on(state, (next) => tracker.setState(widget, next)));
}
