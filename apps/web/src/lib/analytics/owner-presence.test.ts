import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  buildItemEditedProps,
  buildItemOpenedProps,
  buildManualRunProps,
  buildOwnerFunnelProps,
  buildSessionEndedProps,
} from './app-events';
import {
  computePresenceStatus,
  createOwnerPresenceTracker,
  ONLINE_WINDOW_MS,
  SOURCE_STALE_AFTER_MS,
  type OwnerPresenceTracker,
  type PresenceSignal,
} from './owner-presence';

const MIN = 60 * 1000;
const T0 = 1_700_000_000_000;

type SetupOptions = {
  visible?: boolean;
  focused?: boolean;
  sessionId?: string | null;
  flushDebounceMs?: number;
  maxBatchSize?: number;
};

const setup = (opts: SetupOptions = {}) => {
  let visible = opts.visible ?? true;
  let focused = opts.focused ?? true;
  const sent: PresenceSignal[][] = [];
  const tracker = createOwnerPresenceTracker({
    sessionId: opts.sessionId === undefined ? 'session-1' : opts.sessionId,
    deviceId: 'device-a',
    transport: {
      send: (batch) => {
        sent.push([...batch]);
      },
    },
    environment: {
      isVisible: () => visible,
      isFocused: () => focused,
    },
    now: () => Date.now(),
    flushDebounceMs: opts.flushDebounceMs,
    maxBatchSize: opts.maxBatchSize,
  });
  return {
    tracker,
    sent,
    setVisible: (v: boolean) => {
      visible = v;
    },
    setFocused: (f: boolean) => {
      focused = f;
    },
  };
};

let trackers: OwnerPresenceTracker[] = [];

const track = (tracker: OwnerPresenceTracker) => {
  trackers.push(tracker);
  return tracker;
};

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(T0);
});

afterEach(() => {
  for (const tracker of trackers) tracker.dispose();
  trackers = [];
  vi.useRealTimers();
});

describe('presence tracker gating (R50)', () => {
  it('records confirmed visible work and batches it in one debounced send', () => {
    const { tracker, sent } = setup();
    track(tracker);

    tracker.reportOpenContent();
    vi.setSystemTime(T0 + 1000);
    tracker.reportEdit();
    vi.setSystemTime(T0 + 2000);
    tracker.reportSend();
    expect(tracker.pendingCount()).toBe(3);

    vi.advanceTimersByTime(9_999);
    expect(sent).toEqual([]);

    vi.advanceTimersByTime(1);
    expect(sent).toHaveLength(1);
    expect(sent[0]).toEqual([
      { kind: 'open_content', at: T0, sessionId: 'session-1', deviceId: 'device-a' },
      { kind: 'edit', at: T0 + 1000, sessionId: 'session-1', deviceId: 'device-a' },
      { kind: 'send', at: T0 + 2000, sessionId: 'session-1', deviceId: 'device-a' },
    ]);
    expect(tracker.pendingCount()).toBe(0);
  });

  it('records nothing on a hidden tab (AE10)', () => {
    const { tracker, sent, setVisible } = setup({ visible: false });
    track(tracker);

    tracker.reportOpenContent();
    tracker.reportEdit();
    tracker.reportSend();
    tracker.reportManualRun();
    vi.advanceTimersByTime(60_000);

    expect(sent).toEqual([]);
    expect(tracker.pendingCount()).toBe(0);

    // Becoming visible later does not resurrect the dropped acts.
    setVisible(true);
    vi.advanceTimersByTime(60_000);
    expect(sent).toEqual([]);
  });

  it('records nothing when the window is unfocused', () => {
    const { tracker, sent } = setup({ focused: false });
    track(tracker);

    tracker.reportOpenContent();
    vi.advanceTimersByTime(60_000);

    expect(sent).toEqual([]);
    expect(tracker.pendingCount()).toBe(0);
  });

  it('drops background-agent interactions (AE10)', () => {
    const { tracker, sent } = setup();
    track(tracker);

    tracker.reportOpenContent({ agentInitiated: true });
    tracker.reportEdit({ agentInitiated: true });
    tracker.reportSend({ agentInitiated: true });
    tracker.reportManualRun({ agentInitiated: true });
    vi.advanceTimersByTime(60_000);

    expect(sent).toEqual([]);
    expect(tracker.pendingCount()).toBe(0);
  });

  it('records nothing without a verified session id', () => {
    const { tracker, sent } = setup({ sessionId: null });
    track(tracker);

    tracker.reportOpenContent();
    vi.advanceTimersByTime(60_000);
    expect(sent).toEqual([]);

    tracker.setSessionId('session-2');
    tracker.reportEdit();
    vi.advanceTimersByTime(60_000);
    expect(sent).toHaveLength(1);
    expect(sent[0]?.[0]?.sessionId).toBe('session-2');
  });

  it('emits nothing on its own: no autoplay, autoview or periodic checks', () => {
    const { sent, tracker } = setup();
    track(tracker);

    vi.advanceTimersByTime(60 * MIN);
    expect(sent).toEqual([]);
  });

  it('flushes immediately when the batch cap is reached', () => {
    const { tracker, sent } = setup({ maxBatchSize: 2 });
    track(tracker);

    tracker.reportOpenContent();
    expect(sent).toEqual([]);
    tracker.reportEdit();
    expect(sent).toHaveLength(1);
    expect(sent[0]).toHaveLength(2);
  });

  it('a session change drops the stale queue (AE10)', () => {
    const { tracker, sent } = setup();
    track(tracker);

    tracker.reportOpenContent();
    tracker.reportEdit();
    expect(tracker.pendingCount()).toBe(2);

    tracker.setSessionId('session-2');
    expect(tracker.pendingCount()).toBe(0);
    vi.advanceTimersByTime(60_000);

    // The old session's acts are never delivered under the new id.
    expect(sent).toEqual([]);

    tracker.reportSend();
    vi.advanceTimersByTime(60_000);
    expect(sent).toHaveLength(1);
    expect(sent[0]).toEqual([
      { kind: 'send', at: T0 + 60_000, sessionId: 'session-2', deviceId: 'device-a' },
    ]);
  });

  it('stops on session end and resumes on the next verified session', () => {
    const { tracker, sent } = setup();
    track(tracker);

    tracker.reportOpenContent();
    tracker.endSession();
    expect(tracker.pendingCount()).toBe(0);
    vi.advanceTimersByTime(60_000);
    expect(sent).toEqual([]);

    // Sign-out stops recording entirely.
    tracker.reportEdit();
    vi.advanceTimersByTime(60_000);
    expect(sent).toEqual([]);

    tracker.setSessionId('session-9');
    tracker.reportManualRun();
    vi.advanceTimersByTime(60_000);
    expect(sent).toHaveLength(1);
    expect(sent[0]?.[0]).toMatchObject({ kind: 'manual_run', sessionId: 'session-9' });
  });

  it('flush sends only while a session is active', () => {
    const { tracker, sent } = setup();
    track(tracker);

    tracker.reportOpenContent();
    tracker.flush();
    expect(sent).toHaveLength(1);

    tracker.flush();
    expect(sent).toHaveLength(1);
  });
});

describe('computePresenceStatus (R48)', () => {
  it('is online when one of two devices has confirmed recent activity (AE10)', () => {
    expect(
      computePresenceStatus(
        [
          { deviceId: 'desktop', lastActivityAt: T0 - 10 * MIN, lastSeenAt: T0 },
          { deviceId: 'phone', lastActivityAt: T0 - MIN, lastSeenAt: T0 },
        ],
        T0,
      ),
    ).toEqual({ status: 'online', activeDeviceIds: ['phone'] });
  });

  it('is inactive when observation is healthy but the window elapsed', () => {
    expect(
      computePresenceStatus(
        [{ deviceId: 'desktop', lastActivityAt: T0 - 5 * MIN - 1, lastSeenAt: T0 }],
        T0,
      ),
    ).toEqual({ status: 'inactive', activeDeviceIds: [] });
  });

  it('treats activity exactly at the window edge as online', () => {
    expect(
      computePresenceStatus(
        [{ deviceId: 'd', lastActivityAt: T0 - ONLINE_WINDOW_MS, lastSeenAt: T0 }],
        T0,
      ).status,
    ).toBe('online');
  });

  it('is unknown with no observations at all', () => {
    expect(computePresenceStatus([], T0)).toEqual({
      status: 'unknown',
      activeDeviceIds: [],
    });
  });

  it('is unknown when every source is stale, even with recent-looking activity (AE10/AE17)', () => {
    expect(
      computePresenceStatus(
        [
          {
            deviceId: 'lost-tablet',
            lastActivityAt: T0 - MIN,
            lastSeenAt: T0 - SOURCE_STALE_AFTER_MS - 1,
          },
        ],
        T0,
      ),
    ).toEqual({ status: 'unknown', activeDeviceIds: [] });
  });

  it('ignores stale sources but still sees healthy ones', () => {
    expect(
      computePresenceStatus(
        [
          {
            deviceId: 'lost',
            lastActivityAt: T0,
            lastSeenAt: T0 - SOURCE_STALE_AFTER_MS - 1,
          },
          { deviceId: 'alive', lastActivityAt: T0 - 10 * MIN, lastSeenAt: T0 },
        ],
        T0,
      ),
    ).toEqual({ status: 'inactive', activeDeviceIds: [] });
  });
});

describe('owner funnel payload builders (R48/R50)', () => {
  it('keeps allowlisted safe properties', () => {
    expect(
      buildItemOpenedProps({ entityType: 'task', surface: 'mobile_dock' }),
    ).toEqual({ entityType: 'task', surface: 'mobile_dock' });
    expect(
      buildManualRunProps({ routineId: 'r-1', trigger: 'manual', targetKind: 'steps' }),
    ).toEqual({ routineId: 'r-1', trigger: 'manual', targetKind: 'steps' });
    expect(
      buildSessionEndedProps({ reason: 'sign_out', visibleSeconds: 372 }),
    ).toEqual({ reason: 'sign_out', visibleSeconds: 372 });
  });

  it('strips secrets, prompts, responses, emails and document content', () => {
    expect(
      buildItemEditedProps({
        entityType: 'document',
        surface: 'split',
        editKind: 'update',
        token: 'secret-token',
        prompt: 'summarize this',
        response: 'model text',
        email: 'owner@example.com',
        content: 'document body',
        title: 'secret doc',
        nested: { prompt: 'smuggled' },
      }),
    ).toEqual({ entityType: 'document', surface: 'split', editKind: 'update' });
  });

  it('drops non-primitive values even on allowlisted keys', () => {
    expect(
      buildOwnerFunnelProps('item_opened', {
        entityType: ['task'],
        surface: { name: 'x' },
      }),
    ).toEqual({});
  });
});
