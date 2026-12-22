import { createSignal } from 'solid-js';
import type {
  BotBrowser,
  BrowserSession,
  HelpRequest,
} from '../browser/browser';
import type { BrowserSource, Outcome } from '../context/bot-profile-context';

export const REQUEST: HelpRequest = {
  id: 'r1',
  reason: 'Sign in to the shop',
  status: 'waiting',
  createdAt: '2026-12-21T10:00:00Z',
  expiresAt: '2026-12-21T10:30:00Z',
};

export const SESSION: BrowserSession = {
  id: 's1',
  host: 'shop.example.com',
  url: 'https://shop.example.com/login',
  tab: 'first',
  openedAt: '2026-12-21T09:59:00Z',
  state: 'working',
  request: null,
};

export const WAITING: BrowserSession = {
  ...SESSION,
  state: 'waiting',
  request: REQUEST,
};

/** The browser of one bot in memory. */
export function createFakeBrowser(
  initial: BotBrowser = { available: true, session: null },
  showsScreen = true
) {
  const [status, setStatus] = createSignal<'loading' | 'failed' | 'ready'>(
    'ready'
  );
  const [browser, setBrowser] = createSignal(initial);
  /** Every link asked for, by mode, and every press sent. */
  const screens: string[] = [];
  const sent: string[] = [];
  /** The sessions the owner was said to watch. */
  const watched: string[] = [];
  let refusal: Outcome | undefined;
  let screensDown = false;

  const setSession = (session: BrowserSession | null) =>
    setBrowser({ available: true, session });
  const change = async (
    name: string,
    /** Null closes the browser. */
    update: Partial<BrowserSession> | null
  ): Promise<Outcome> => {
    sent.push(name);
    const refused = refusal;
    refusal = undefined;
    if (refused) return refused;
    const { session } = browser();
    if (session) setSession(update && { ...session, ...update });
    return { ok: true };
  };
  const requestAs = (requestStatus: HelpRequest['status']) => {
    const request = browser().session?.request;
    return request ? { ...request, status: requestStatus } : null;
  };

  const source: BrowserSource = {
    showsScreen,
    browser: {
      status,
      data: () => (status() === 'ready' ? browser() : undefined),
      retry: () => setStatus('ready'),
    },
    openScreen: async (_sessionId, mode) => {
      screens.push(mode);
      if (screensDown) return { ok: false };
      return {
        ok: true,
        url: `https://live.browser.run/${mode}/${screens.length}`,
      };
    },
    watching: async (sessionId) => {
      watched.push(sessionId);
    },
    take: () => change('take', { state: 'taken', request: requestAs('taken') }),
    handBack: (_sessionId, as) =>
      change(`handBack:${as}`, {
        state: 'working',
        request: requestAs(as === 'done' ? 'completed' : 'cancelled'),
      }),
    close: () => change('close', null),
  };

  return {
    source,
    screens,
    sent,
    watched,
    setStatus,
    setBrowser,
    setSession,
    refuseNext: (code: number) => {
      refusal = { ok: false, status: code };
    },
    setScreensDown: (down: boolean) => {
      screensDown = down;
    },
  };
}
