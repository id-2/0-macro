import { fireAndForget } from '@core/util/fireAndForget';
import { makeEventListener } from '@solid-primitives/event-listener';
import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
  on,
  onCleanup,
} from 'solid-js';
import type { ScreenLink } from '../context/bot-profile-context';
import type { ScreenMode } from './browser';

/** How long the screen may take to appear before it counts as failed. */
const LOAD_TIMEOUT_MS = 20_000;
/** A screen left in the background this long may have lost its connection, and
 *  its link no longer opens a new one. */
const STALE_AFTER_HIDDEN_MS = 60_000;
/** Well inside the minute after which the server stops counting the owner as
 *  watching. */
const PRESENCE_MS = 20_000;

export type ScreenTarget = {
  sessionId: string;
  mode: ScreenMode;
  /** Changes when the person asks to load the screen again. */
  round: number;
  /** The tab on screen, which is the only one a link shows. Undefined while it
   *  isn't known. */
  tab: string | undefined;
};

type LinkState =
  | { phase: 'closed' | 'starting' | 'failed' }
  /** Only here, in memory, is the link kept, and only while it is shown. */
  | { phase: 'loading' | 'shown'; url: string };

function sameTarget(a: ScreenTarget | undefined, b: ScreenTarget | undefined) {
  return (
    a?.sessionId === b?.sessionId &&
    a?.mode === b?.mode &&
    a?.round === b?.round &&
    a?.tab === b?.tab
  );
}

/**
 * The live link behind one screen. Whoever holds the link sees the bot's
 * browser, so a new one is asked for each time the screen opens, changes mode,
 * goes on in another tab or may have expired, and it is dropped as the screen closes. While the
 * screen shows and its tab is visible, the server hears that the owner watches.
 */
export function createScreenLink(input: {
  /** Undefined closes the screen. */
  target: Accessor<ScreenTarget | undefined>;
  open(sessionId: string, mode: ScreenMode): Promise<ScreenLink>;
  watching(sessionId: string): Promise<void>;
}) {
  const [state, setState] = createSignal<LinkState>({ phase: 'closed' });
  const [visible, setVisible] = createSignal(!document.hidden);
  // Polls build the target anew, which must not reload the screen.
  const target = createMemo(input.target, undefined, { equals: sameTarget });
  let attempt = 0;
  let loadTimer: ReturnType<typeof setTimeout> | undefined;
  let hiddenAt: number | undefined;

  const close = () => {
    attempt++;
    clearTimeout(loadTimer);
    setState({ phase: 'closed' });
  };

  const start = async (wanted: ScreenTarget) => {
    close();
    const mine = attempt;
    const fail = () => {
      if (mine !== attempt) return;
      close();
      setState({ phase: 'failed' });
    };
    setState({ phase: 'starting' });
    loadTimer = setTimeout(fail, LOAD_TIMEOUT_MS);

    const link = await input.open(wanted.sessionId, wanted.mode);
    if (mine !== attempt) return;
    if (link.ok) setState({ phase: 'loading', url: link.url });
    else fail();
  };

  const renew = () => {
    const wanted = target();
    if (wanted) fireAndForget(start(wanted), 'bot-browser');
  };

  createEffect(on(target, (wanted) => (wanted ? renew() : close())));
  onCleanup(close);

  makeEventListener(document, 'visibilitychange', () => {
    setVisible(!document.hidden);
    if (document.hidden) {
      hiddenAt = Date.now();
      return;
    }
    const away = hiddenAt === undefined ? 0 : Date.now() - hiddenAt;
    hiddenAt = undefined;
    if (away >= STALE_AFTER_HIDDEN_MS) renew();
  });
  makeEventListener(window, 'online', renew);

  const watched = createMemo(() =>
    state().phase === 'shown' && visible() ? target()?.sessionId : undefined
  );
  createEffect(
    on(watched, (sessionId) => {
      if (!sessionId) return;
      const say = () => fireAndForget(input.watching(sessionId), 'bot-browser');
      say();
      const timer = setInterval(say, PRESENCE_MS);
      onCleanup(() => clearInterval(timer));
    })
  );

  return {
    phase: () => state().phase,
    url: () => {
      const current = state();
      return 'url' in current ? current.url : undefined;
    },
    renew,
    /** The frame has loaded `url`. */
    loaded: (url: string) => {
      const current = state();
      if (current.phase !== 'loading' || current.url !== url) return;
      clearTimeout(loadTimer);
      setState({ phase: 'shown', url });
    },
  };
}
