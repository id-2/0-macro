import {
  type Accessor,
  createContext,
  createSignal,
  onCleanup,
  onMount,
  useContext,
} from 'solid-js';

/** On while at least one mounted component holds it. */
function createHeldFlag(): { on: Accessor<boolean>; hold: () => void } {
  const [holders, setHolders] = createSignal(0);
  return {
    on: () => holders() > 0,
    hold: () =>
      onMount(() => {
        setHolders((count) => count + 1);
        onCleanup(() => setHolders((count) => count - 1));
      }),
  };
}

/** How the page on screen wants the macOS overlay title bar; `RootFrame` owns it. */
export function createTitleBarState() {
  return {
    /** The page is outside the app, with no split or tab for the bar to act on. */
    controlsHidden: createHeldFlag(),
    /** The page draws its own background up to the window's top edge. */
    overPage: createHeldFlag(),
  };
}

export const TitleBarContext =
  createContext<ReturnType<typeof createTitleBarState>>();

export function useHiddenTitleBarControls() {
  useContext(TitleBarContext)?.controlsHidden.hold();
}

export function useTitleBarOverPage() {
  useContext(TitleBarContext)?.overPage.hold();
}
