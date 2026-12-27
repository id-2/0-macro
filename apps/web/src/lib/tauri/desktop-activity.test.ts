import {
  noteSessionActivity,
  publishSessionTurn,
  resetSessionTurns,
} from '@core/agent-session/session-turn';
import { beginRoxTransfer } from '@core/util/rox-activity';
import { createRoot, createSignal } from 'solid-js';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { connectDesktopActivity } from './desktop-activity';

const native = vi.hoisted(() => ({
  sends: vi.fn(
    async (_target: unknown, _name: string, _payload: unknown) => {}
  ),
  handlers: new Map<string, (event: { payload: unknown }) => void>(),
}));
vi.mock('@tauri-apps/api/event', () => ({ emitTo: native.sends }));
vi.mock('@tauri-apps/api/webviewWindow', () => ({
  getCurrentWebviewWindow: () => ({
    async listen(name: string, fn: (event: { payload: unknown }) => void) {
      native.handlers.set(name, fn);
      return () => {
        native.handlers.delete(name);
      };
    },
  }),
}));

type Inputs = Parameters<typeof connectDesktopActivity>[0];
const latest = () => native.sends.mock.calls.at(-1)?.[2];

let stop: () => void;
function mount() {
  const [language, setLanguage] = createSignal('ru');
  let row!: Parameters<Inputs['subscribeRows']>[0];
  const opened: string[] = [];
  createRoot((dispose) => {
    stop = dispose;
    connectDesktopActivity({
      user: 'viewer',
      language,
      subscribeRows: (fn) => {
        row = fn;
        return () => {};
      },
      open: (action) => opened.push(action),
    });
  });
  return { row, opened, setLanguage };
}

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  stop();
  native.sends.mockClear();
  native.handlers.clear();
  resetSessionTurns();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it('coalesces live sessions, ignores old failures, log noise and another account, and sends only totals', async () => {
  const { row } = mount();
  await vi.advanceTimersByTimeAsync(0);
  expect(native.sends).toHaveBeenCalledTimes(1);
  for (let i = 0; i < 100; i++) {
    publishSessionTurn('private-' + i, 'starting');
    publishSessionTurn('private-' + i, 'running');
  }
  row('viewer', 'private-2', 'blocked');
  row('viewer', 'private-2', 'blocked');
  row('viewer', 'private-9', 'failed');
  row('other', 'private-3', 'disconnected');
  publishSessionTurn('historical', 'failed');
  noteSessionActivity('private-2');
  await vi.advanceTimersByTimeAsync(100);
  expect(native.sends).toHaveBeenCalledTimes(2);
  expect(native.sends.mock.calls.at(-1)).toEqual([
    { kind: 'App' },
    'rox-desktop-activity',
    {
      connected: true,
      locale: 'ru',
      running: 98,
      waiting: 1,
      failed: 1,
      uploads: 0,
      downloads: 0,
      transfer: 'idle',
      reducedMotion: false,
    },
  ]);
  row('viewer', 'private-2', 'idle');
  await vi.advanceTimersByTimeAsync(5100);
  expect(latest()).toMatchObject({ running: 98, waiting: 0, failed: 0 });
  expect(vi.getTimerCount()).toBe(0);
});

it('preserves simultaneous upload and download counts across remount and reports a partial failure', async () => {
  const up = beginRoxTransfer('upload');
  const down = beginRoxTransfer('download');
  try {
    mount();
    await vi.advanceTimersByTimeAsync(0);
    expect(latest()).toMatchObject({
      uploads: 1,
      downloads: 1,
      transfer: 'idle',
    });
    down('error');
    await vi.advanceTimersByTimeAsync(100);
    expect(latest()).toMatchObject({
      uploads: 1,
      downloads: 0,
      transfer: 'idle',
    });
    up('success');
    await vi.advanceTimersByTimeAsync(100);
    expect(latest()).toMatchObject({
      uploads: 0,
      downloads: 0,
      transfer: 'error',
    });
    await vi.advanceTimersByTimeAsync(2500);
    expect(latest()).toMatchObject({ transfer: 'idle' });
  } finally {
    up();
    down();
  }
});

it('replies to a native restart, filters destinations and resets on sign-out', async () => {
  const media = Object.assign(new EventTarget(), { matches: false });
  vi.stubGlobal('matchMedia', () => media);
  const { setLanguage, opened } = mount();
  await vi.advanceTimersByTimeAsync(0);
  const open = native.handlers.get('rox-desktop-open');
  open?.({ payload: 'agents' });
  open?.({ payload: 'arbitrary-url' });
  open?.({ payload: 'transfers' });
  expect(opened).toEqual(['agents', 'transfers']);
  media.matches = true;
  media.dispatchEvent(new Event('change'));
  setLanguage('en');
  publishSessionTurn('session', 'blocked');
  native.handlers.get('rox-desktop-ready')?.({ payload: null });
  expect(latest()).toMatchObject({
    connected: true,
    waiting: 1,
    reducedMotion: true,
    locale: 'en',
  });
  stop();
  open?.({ payload: 'agents' });
  expect(opened).toHaveLength(2);
  await vi.advanceTimersByTimeAsync(200);
  expect(latest()).toMatchObject({ connected: false, waiting: 0 });
  expect(native.handlers.size).toBe(0);
});

it('unregisters pending listeners if the window closes before IPC setup completes', async () => {
  mount();
  stop();
  await vi.advanceTimersByTimeAsync(1000);
  expect(native.handlers.size).toBe(0);
  expect(native.sends).toHaveBeenCalledTimes(1);
  expect(latest()).toMatchObject({ connected: false });
});
