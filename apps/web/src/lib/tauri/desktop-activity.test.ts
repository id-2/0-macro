import {
  noteSessionActivity,
  publishSessionTurn,
  resetSessionTurns,
} from '@core/agent-session/session-turn';
import { trackUpload } from '@core/component/UploadProgress/uploadProgress';
import type { Material } from '@core/identity/finish';
import { clearRoxActivity } from '@core/rox-activity';
import { beginRoxTransfer } from '@core/util/rox-activity';
import type {
  FoldedMessage,
  PlanEntryStatus,
} from '@service-agent-fold/generated/types';
import { createRoot, createSignal } from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { activityDestination } from './activity-link';
import {
  connectDesktopActivity,
  createActivitySnapshot,
  createDesktopReporter,
  observeGuestMotion,
} from './desktop-activity';
import { trackDesktopPlan } from './desktop-activity-plans';
import {
  activityVisibility,
  connectIOSActivity,
  setActivityVisibility,
  widgetStatus,
} from './ios-activity';

const native = vi.hoisted(() => ({
  sends: vi.fn(
    async (_target: unknown, _name: string, _payload: unknown) => {}
  ),
  unavailable: '',
  handlers: new Map<string, (event: { payload: unknown }) => void>(),
}));
vi.mock('@tauri-apps/api/event', () => ({ emitTo: native.sends }));
vi.mock('@tauri-apps/api/webviewWindow', () => ({
  getCurrentWebviewWindow: () => ({
    label: 'main',
    async listen(name: string, fn: (event: { payload: unknown }) => void) {
      if (name === native.unavailable) throw new Error('listener unavailable');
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
let report: Inputs['report'];
function mount(user = 'viewer') {
  const [language, setLanguage] = createSignal('ru');
  const [reflections, setReflections] = createSignal(true);
  const [material, setMaterial] = createSignal<Material>('clear');
  let row!: Parameters<Inputs['subscribeRows']>[0];
  const opened: string[] = [];
  createRoot((dispose) => {
    stop = dispose;
    connectDesktopActivity({
      report,
      user,
      language,
      material,
      reflections,
      subscribeRows: (fn) => {
        row = fn;
        return () => {};
      },
      open: (action, _, session) => opened.push(session?.() ?? action),
    });
  });
  return { row, opened, setLanguage, setMaterial, setReflections };
}

beforeEach(() => {
  stop = () => {};
  vi.useFakeTimers();
  report = createDesktopReporter();
});

afterEach(() => {
  stop();
  native.sends.mockClear();
  native.handlers.clear();
  native.unavailable = '';
  resetSessionTurns();
  vi.useRealTimers();
  vi.restoreAllMocks();
  clearRoxActivity();
  localStorage.clear();
  vi.unstubAllGlobals();
});

it('reports only motion before sign-in and detaches on root disposal', () => {
  const media = Object.assign(new EventTarget(), { matches: false });
  vi.stubGlobal('matchMedia', () => media);
  createRoot((dispose) => {
    stop = dispose;
    observeGuestMotion();
  });
  media.matches = true;
  media.dispatchEvent(new Event('change'));
  stop();
  media.matches = false;
  media.dispatchEvent(new Event('change'));
  expect(native.sends.mock.calls).toEqual([
    [{ kind: 'App' }, 'rox-desktop-motion', false],
    [{ kind: 'App' }, 'rox-desktop-motion', true],
  ]);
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
      generation: expect.any(Number),
      sequence: expect.any(Number),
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

it('retries a lost sign-out report even though no new events will arrive', async () => {
  const { row } = mount();
  row('viewer', 'agent', 'blocked');
  await vi.advanceTimersByTimeAsync(0);
  expect(latest()).toMatchObject({ connected: true, waiting: 1 });
  native.sends.mockRejectedValueOnce(new Error('IPC interrupted'));
  stop();
  await vi.advanceTimersByTimeAsync(0);
  expect(native.sends).toHaveBeenCalledTimes(3);
  expect(latest()).toMatchObject({ connected: false, waiting: 0 });
  expect(vi.getTimerCount()).toBe(0);
});

it('orders in-flight reports, clears the old viewer and skips obsolete counts on account change', async () => {
  let release!: () => void;
  const stalled = new Promise<void>((resolve) => {
    release = resolve;
  });
  const delivered: unknown[] = [];
  native.sends.mockImplementation(async (_target, _event, payload) => {
    delivered.push(payload);
  });
  native.sends.mockImplementationOnce(async (_target, _event, payload) => {
    await stalled;
    delivered.push(payload);
  });
  try {
    const old = mount();
    old.row('viewer', 'a', 'running');
    await vi.advanceTimersByTimeAsync(0);
    old.row('viewer', 'a', 'blocked');
    await vi.advanceTimersByTimeAsync(100);
    stop();
    old.row('viewer', 'a', 'failed');
    // Only the outstanding IPC deadline survives the old scope.
    expect(vi.getTimerCount()).toBe(1);
    const current = mount('next');
    current.row('viewer', 'a', 'blocked');
    current.row('next', 'b', 'running');
    current.row('next', 'b', null);
    await vi.advanceTimersByTimeAsync(0);
    release();
    await vi.advanceTimersByTimeAsync(0);
    expect(vi.getTimerCount()).toBe(0);
    expect(delivered).toMatchObject([
      { connected: true, running: 1, waiting: 0 },
      { connected: false, running: 0, waiting: 0 },
      { connected: true, running: 0, waiting: 0 },
    ]);
  } finally {
    release();
    native.sends.mockReset();
  }
});

it('delivers sign-out after a permanently lost acknowledgement and stops the timer', async () => {
  native.sends.mockImplementationOnce(() => new Promise<void>(() => {}));
  const { row } = mount();
  row('viewer', 'a', 'running');
  await vi.advanceTimersByTimeAsync(0);
  const previous = latest() as { sequence: number };
  stop();
  await vi.advanceTimersByTimeAsync(2000);
  expect(latest()).toMatchObject({
    connected: false,
    running: 0,
    sequence: previous.sequence + 1,
  });
  expect(native.sends).toHaveBeenCalledTimes(2);
  expect(vi.getTimerCount()).toBe(0);
});

it('keeps reporting when the optional native focus listener is unavailable', async () => {
  native.unavailable = 'rox-desktop-ready';
  const { row } = mount();
  await vi.advanceTimersByTimeAsync(0);
  row('viewer', 'a', 'running');
  await vi.advanceTimersByTimeAsync(100);
  expect(latest()).toMatchObject({ connected: true, running: 1 });
});

it('resends current totals once for the replacement document even without focus events', async () => {
  native.unavailable = 'rox-desktop-ready';
  const { row, opened } = mount();
  row('viewer', 'a', 'blocked');
  await vi.advanceTimersByTimeAsync(0);
  const reply = native.handlers.get('rox-desktop-open');
  const { generation } = latest() as { generation: number };
  for (const value of [
    generation + 1,
    generation,
    generation + 1,
    -1,
    1.5,
    2 ** 34,
  ]) {
    reply?.({ payload: { generation: value } });
  }
  await vi.advanceTimersByTimeAsync(0);
  expect(native.sends).toHaveBeenCalledTimes(2);
  expect(latest()).toMatchObject({ generation: generation + 1, waiting: 1 });
  expect(opened).toEqual([]);
});

it('retries menu setup on focus and acknowledges the latest counts only after setup', async () => {
  native.unavailable = 'rox-desktop-open';
  const { row, opened } = mount();
  row('viewer', 'agent', 'running');
  await vi.advanceTimersByTimeAsync(100);
  expect(native.sends).not.toHaveBeenCalled();
  native.unavailable = '';
  const focus = native.handlers.get('rox-desktop-ready');
  focus?.({ payload: null });
  focus?.({ payload: null });
  row('viewer', 'agent', 'blocked');
  await vi.advanceTimersByTimeAsync(0);
  expect(native.sends).toHaveBeenCalledOnce();
  expect(latest()).toMatchObject({ connected: true, running: 0, waiting: 1 });
  native.handlers.get('rox-desktop-open')?.({ payload: 'agents' });
  expect(opened).toEqual(['agents']);
});

it('opens the oldest unresolved session locally and falls back when it settles', async () => {
  const { row, opened } = mount();
  await vi.advanceTimersByTimeAsync(0);
  const open = (payload: unknown) =>
    native.handlers.get('rox-desktop-open')?.({ payload });
  row('other', 'private-foreign', 'blocked');
  row('viewer', 'private-history', 'failed');
  row('viewer', 'private-first', 'blocked');
  row('viewer', 'private-second', 'blocked');
  row('viewer', 'private-first', 'blocked');
  open('waiting');
  open('failed');
  open({ action: 'failed', id: 'arbitrary' });
  row('viewer', 'private-first', 'failed');
  open('waiting');
  open('failed');
  row('viewer', 'private-first', 'running');
  open('failed');
  row('viewer', 'private-second', 'failed');
  open('waiting');
  open('failed');
  await vi.advanceTimersByTimeAsync(5000);
  open('failed');
  expect(opened).toEqual([
    'private-first',
    'agents',
    'private-second',
    'private-first',
    'agents',
    'agents',
    'private-second',
    'agents',
  ]);
  expect(JSON.stringify(native.sends.mock.calls)).not.toContain('private');
});

function agentPlan(
  session: string,
  ...statuses: PlanEntryStatus[]
): FoldedMessage {
  return {
    agentSessionId: session,
    author: { kind: 'agent' },
    key: '5:agent',
    turn: 5,
    requestId: null,
    pending: false,
    postedAt: null,
    stop: null,
    phase: null,
    segments: [],
    parts: [
      {
        kind: 'plan',
        entries: [
          { content: 'private-old', priority: 'high', status: 'completed' },
        ],
      },
      {
        kind: 'plan',
        entries: statuses.map((status) => ({
          content: 'private-entry',
          priority: 'medium',
          status,
        })),
      },
    ],
  };
}

it('negotiates bounded plan and byte snapshots and coalesces rapid updates', async () => {
  const { row } = mount();
  const stopUpload = beginRoxTransfer('upload');
  const upload = trackUpload('private-file', 300);
  // Streaming folds reconcile an existing message in place.
  const [messages, setMessages] = createStore<FoldedMessage[]>([
    agentPlan('private-a', 'completed', 'pending', 'in_progress'),
  ]);
  const setFirst = (message: FoldedMessage) =>
    setMessages(reconcile([message], { key: 'key' }));
  const closePlans = createRoot((dispose) => {
    trackDesktopPlan(
      () => 'viewer',
      () => 'private-a',
      () => messages.at(-1)
    );
    trackDesktopPlan(
      () => 'other',
      () => 'private-a',
      () => agentPlan('private-a', 'completed')
    );
    trackDesktopPlan(
      () => 'viewer',
      () => 'private-c',
      () => agentPlan('private-c', 'pending')
    );
    trackDesktopPlan(
      () => 'viewer',
      () => 'private-b',
      () => agentPlan('private-b', 'completed', 'pending')
    );
    trackDesktopPlan(
      () => 'viewer',
      () => 'private-d',
      () => agentPlan('private-d', 'completed')
    );
    return dispose;
  });
  try {
    for (const id of ['a', 'b', 'c', 'd', 'a'])
      row('viewer', 'private-' + id, 'running');
    upload.sending(30);
    await vi.advanceTimersByTimeAsync(100);
    expect(latest()).not.toHaveProperty('progress');
    expect(latest()).not.toHaveProperty('uploadProgress');
    const { generation } = latest() as { generation: number };
    const negotiate = (value: number, supportsProgress?: boolean) =>
      native.handlers.get('rox-desktop-open')?.({
        payload: { generation: value, supportsProgress },
      });
    negotiate(generation, true);
    negotiate(generation, true);
    await vi.advanceTimersByTimeAsync(0);
    expect(native.sends).toHaveBeenCalledTimes(2);
    expect(latest()).toMatchObject({
      progress: [33, 50, 0],
      uploadProgress: [10],
    });
    for (let i = 31; i <= 200; i++) upload.sending(i);
    setFirst(agentPlan('private-a', 'completed', 'completed', 'in_progress'));
    await vi.advanceTimersByTimeAsync(100);
    expect(native.sends).toHaveBeenCalledTimes(3);
    expect(latest()).toMatchObject({
      progress: [66, 50, 0],
      uploadProgress: [66],
    });
    row('viewer', 'private-b', 'blocked');
    setFirst(agentPlan('private-a'));
    upload.processing();
    await vi.advanceTimersByTimeAsync(100);
    expect(latest()).toMatchObject({ progress: [0, 100] });
    expect(latest()).not.toHaveProperty('uploadProgress');
    setFirst({
      ...agentPlan('private-a', 'completed'),
      stop: { kind: 'end_turn' },
    });
    await vi.advanceTimersByTimeAsync(100);
    expect(native.sends).toHaveBeenCalledTimes(4);
    expect(JSON.stringify(native.sends.mock.calls)).not.toContain('private');
    closePlans();
    await vi.advanceTimersByTimeAsync(100);
    expect(latest()).not.toHaveProperty('progress');
    negotiate(generation + 1);
    negotiate(generation, true);
    upload.sending(300);
    await vi.advanceTimersByTimeAsync(100);
    expect(latest()).not.toHaveProperty('uploadProgress');
  } finally {
    closePlans();
    upload.done();
    stopUpload();
  }
});

it('shares decision, background and interruption counts without disclosing destinations', async () => {
  const id = 'e4e2c380-f66e-41e4-90c8-0bf3fa032bef';
  const failed = 'ab0d8369-eeaa-4c17-89de-b9ce05ff971a';
  let row!: Parameters<Inputs['subscribeRows']>[0];
  const { snapshot } = createRoot((dispose) => {
    stop = dispose;
    return createActivitySnapshot('viewer', (fn) => {
      row = fn;
      return () => {};
    });
  });

  row('other', 'foreign', 'blocked');
  row('viewer', 'historical', 'disconnected');
  row('viewer', 'active', 'running');
  row('viewer', failed, 'running');
  row('viewer', failed, 'disconnected');
  row('viewer', failed, 'disconnected');
  row('viewer', id, 'blocked');
  expect(snapshot()).toEqual({
    running: 1,
    waiting: 1,
    failed: 1,
    uploads: 0,
    downloads: 0,
    transfer: 'idle',
    progress: [],
    uploadProgress: [],
  });
  expect(activityDestination('activity=waiting')).toBe('/agents/' + id);
  expect(activityDestination('activity=failed')).toBe('/agents/' + failed);
  expect(activityDestination('activity=waiting&id=foreign')).toBeUndefined();
  row('viewer', id, 'running');
  expect(activityDestination('activity=waiting')).toBe('/agents');
  expect(snapshot()).toMatchObject({ running: 2, waiting: 0 });
  await vi.advanceTimersByTimeAsync(5000);
  expect(snapshot().failed).toBe(0);
  expect(activityDestination('activity=failed')).toBe('/agents');
  row('viewer', id, 'blocked');
  stop();
  row('viewer', failed, 'blocked');
  expect(activityDestination('activity=waiting')).toBe('/agents');
  expect(native.sends).not.toHaveBeenCalled();
});

it('negotiates material independently and forgets it when a legacy shell takes over', async () => {
  const { setMaterial, setReflections, row } = mount();
  row('viewer', 'session', 'blocked');
  setMaterial('clear');
  await vi.advanceTimersByTimeAsync(0);
  expect(latest()).not.toHaveProperty('material');
  const { generation } = latest() as { generation: number };
  const capabilities = (payload: unknown) =>
    native.handlers.get('rox-desktop-open')?.({ payload });
  capabilities({ generation, supportsProgress: true });
  capabilities({ generation, supportsMaterial: 'true' });
  await vi.advanceTimersByTimeAsync(0);
  expect(latest()).not.toHaveProperty('material');
  capabilities({ generation, supportsMaterial: true });
  await vi.advanceTimersByTimeAsync(0);
  expect(latest()).toMatchObject({ material: 'clear', waiting: 1 });
  setReflections(false);
  setMaterial('frost');
  setMaterial('prism');
  await vi.advanceTimersByTimeAsync(100);
  expect(latest()).toMatchObject({ material: 'prism', reflections: false });
  capabilities({ generation: generation + 1 });
  capabilities({ generation, supportsMaterial: true });
  await vi.advanceTimersByTimeAsync(0);
  expect(latest()).not.toHaveProperty('material');
});

type IOSInputs = Parameters<typeof connectIOSActivity>;
const base = {
  running: 1,
  waiting: 0,
  failed: 0,
  uploads: 0,
  downloads: 0,
  transfer: 'idle' as const,
  progress: [0],
  uploadProgress: [],
};

function mountIOS() {
  const [viewer, setViewer] = createSignal<string | undefined>('first');
  const send = vi.fn<IOSInputs[2]>().mockResolvedValue(undefined);
  let row!: Parameters<IOSInputs[1]>[0];
  vi.spyOn(document, 'hidden', 'get').mockReturnValue(false);
  stop = createRoot((dispose) => {
    connectIOSActivity(
      viewer,
      (fn) => {
        row = fn;
        return () => {};
      },
      send
    );
    return dispose;
  });
  return {
    send,
    setViewer,
    row: () => row,
    latest: () => send.mock.calls.at(-1)?.[0],
  };
}
it('keeps decision priority and never infers the progress of a whole group', () => {
  const competing = { ...base, waiting: 1, failed: 1, downloads: 1 };
  expect(widgetStatus(competing, 'error', 'numbers')).toEqual({
    phase: 'decision',
    material: 'clear',
  });
  expect(
    widgetStatus({ ...competing, waiting: 0 }, 'parallel', 'numbers').phase
  ).toBe('failure');
  expect(
    widgetStatus({ ...base, progress: [] }, 'thinking', 'numbers')
  ).not.toHaveProperty('percent');
  expect(
    widgetStatus({ ...base, running: 2 }, 'parallel', 'numbers')
  ).not.toHaveProperty('percent');
  expect(
    widgetStatus(
      { ...base, uploads: 2, uploadProgress: [80] },
      'syncing',
      'numbers'
    )
  ).not.toHaveProperty('percent');
  expect(widgetStatus(base, 'thinking', 'numbers')).toEqual({
    phase: 'working',
    material: 'clear',
    agents: 1,
    percent: 0,
  });
  expect(widgetStatus(base, 'thinking', 'status')).toEqual({
    phase: 'working',
    material: 'clear',
  });
  expect(widgetStatus(base, 'thinking', 'off')).toEqual({ phase: 'off' });
});

it('shares nothing before opt-in, scopes consent per user, and clears on logout', async () => {
  const { send, setViewer, row, latest } = mountIOS();
  const old = row();
  old('first', 'private', 'running');
  await vi.advanceTimersByTimeAsync(0);
  expect(send.mock.calls).toEqual([[{ phase: 'off' }]]);
  setActivityVisibility('numbers');
  await vi.advanceTimersByTimeAsync(0);
  expect(latest()).toEqual({
    phase: 'working',
    material: 'clear',
    agents: 1,
    startLive: true,
  });
  old('first', 'private', 'running');
  await vi.advanceTimersByTimeAsync(0);
  expect(send).toHaveBeenCalledTimes(2);
  setViewer('second');
  old('first', 'private', 'blocked');
  await vi.advanceTimersByTimeAsync(0);
  expect(activityVisibility()).toBe('off');
  expect(latest()).toEqual({ phase: 'off' });
  setActivityVisibility('status');
  await vi.advanceTimersByTimeAsync(0);
  expect(latest()).toEqual({ phase: 'idle', material: 'clear' });
  setViewer('first');
  await vi.advanceTimersByTimeAsync(0);
  expect(activityVisibility()).toBe('numbers');
  expect(send.mock.calls.slice(-2)).toEqual([
    [{ phase: 'off' }],
    [{ phase: 'idle', material: 'clear' }],
  ]);
  setViewer(undefined);
  await vi.advanceTimersByTimeAsync(0);
  expect(latest()).toEqual({ phase: 'off' });
  expect(activityVisibility()).toBe('off');
  expect(JSON.stringify(send.mock.calls)).not.toContain('private');
  expect(vi.getTimerCount()).toBe(0);
});

it('coalesces byte samples, interrupts delayed updates on privacy change, and resumes foreground activity', async () => {
  const { send, latest } = mountIOS();
  const hide = vi.spyOn(document, 'hidden', 'get').mockReturnValue(true);
  const stop = beginRoxTransfer('upload');
  const upload = trackUpload('private', 100);
  try {
    upload.sending(1);
    setActivityVisibility('numbers');
    await vi.advanceTimersByTimeAsync(0);
    expect(latest()).toEqual({
      phase: 'uploading',
      percent: 1,
      material: 'clear',
    });
    const count = send.mock.calls.length;
    for (let i = 2; i <= 40; i++) upload.sending(i);
    await vi.advanceTimersByTimeAsync(999);
    expect(send).toHaveBeenCalledTimes(count);
    await vi.advanceTimersByTimeAsync(1);
    expect(latest()).toMatchObject({ percent: 40 });
    upload.sending(52);
    setActivityVisibility('status');
    await vi.advanceTimersByTimeAsync(2000);
    expect(latest()).toEqual({ phase: 'uploading', material: 'clear' });
    hide.mockReturnValue(false);
    document.dispatchEvent(new Event('visibilitychange'));
    await vi.advanceTimersByTimeAsync(0);
    expect(latest()).toEqual({
      phase: 'uploading',
      material: 'clear',
      startLive: true,
    });
    publishSessionTurn('private', 'blocked');
    await vi.advanceTimersByTimeAsync(0);
    expect(latest()).toMatchObject({ phase: 'decision' });
    setActivityVisibility('off');
    await vi.advanceTimersByTimeAsync(120000);
    expect(latest()).toEqual({ phase: 'off' });
  } finally {
    upload.done();
    stop();
  }
});
