import { type Span, Telemetry } from '@rox-one/observability';
import { afterEach, describe, expect, it, vi } from 'vitest';
import * as logger from './logger';
import type { RawUpdate } from './shared';
import { disposeTelemetryFor } from './telemetry';
import { MockLiveSyncSource, MockWALStore, makeTestWAL } from './testing';
import { type WALEntry, WALSyncer } from './wal';

const DAY_MS = 24 * 60 * 60 * 1000;

afterEach(() => {
  disposeTelemetryFor('wal-telemetry-test');
  vi.restoreAllMocks();
});

function makeWAL(live: MockLiveSyncSource) {
  return makeTestWAL(live);
}

async function undeliveredCount(
  walStore: MockWALStore<RawUpdate>
): Promise<number> {
  const entries = await walStore.getAll();
  return entries.filter((e) => !e.delivered).length;
}

// Flush retry logic:
// When append is called while a flush is already running:
//   1. isFlushing = true — the new flush() call returns immediately at the guard
//   2. hasNewPending = true — set by append to mark that something new arrived
// When the current flush finishes:
//   - If it succeeded (delivered everything) AND hasNewPending is true → runs flush() again
//     to pick up what arrived during the in-flight flush
//   - If it failed (network down) → doesn't re-run, keeps the items queued (and in the store) for the
//     next reconnect event to trigger
//
// WAL entries are marked delivered (not deleted) on ack. They are only dropped when
// pruneDelivered() is called by the snapshot tick after a durable snapshot save.

describe('WALSyncer', () => {
  it('retries failed initialization on demand and shares the retry across callers', async () => {
    vi.spyOn(logger, 'logSyncService').mockImplementation(() => {});
    const store = new MockWALStore<RawUpdate>();
    const error = new DOMException('Temporarily unavailable', 'UnknownError');
    const retry = Promise.withResolvers<WALEntry<RawUpdate>[]>();
    const read = vi
      .spyOn(store, 'getAll')
      .mockRejectedValueOnce(error)
      .mockReturnValueOnce(retry.promise);
    const push = vi.fn(async () => true);
    const wal = new WALSyncer(store, push);

    await expect(wal.ready()).rejects.toBe(error);
    expect(read).toHaveBeenCalledOnce();
    const ready = wal.ready();
    expect(wal.ready()).toBe(ready);
    const append = wal.append(new Uint8Array([1]));
    expect(read).toHaveBeenCalledTimes(2);
    expect(await store.count()).toBe(0);

    retry.resolve([]);
    await append;
    await wal.pendingFlush;
    await wal.ready();
    expect(read).toHaveBeenCalledTimes(2);
    expect(push).toHaveBeenCalledExactlyOnceWith([new Uint8Array([1])]);
  });

  it('handles constructor setup failure even when no caller immediately awaits ready', async () => {
    const log = vi.spyOn(logger, 'logSyncService').mockImplementation(() => {});
    const store = new MockWALStore<RawUpdate>();
    const error = new Error('Initial read failed');
    const read = vi.spyOn(store, 'getAll').mockRejectedValueOnce(error);
    const wal = new WALSyncer(store, async () => true);

    await vi.waitFor(() =>
      expect(log).toHaveBeenCalledWith(
        expect.objectContaining({
          context: {
            misc: expect.objectContaining({
              errStack: error.stack,
              'wal.stage': 'initialization',
            }),
          },
        })
      )
    );
    expect(read).toHaveBeenCalledOnce();
    await wal.ready();
    expect(read).toHaveBeenCalledTimes(2);
  });

  it('reports distinct flush failures with their stacks during the same outage', async () => {
    const log = vi.spyOn(logger, 'logSyncService').mockImplementation(() => {});
    const store = new MockWALStore<RawUpdate>();
    const first = new Error('Push failed');
    const second = new Error('Push failed');
    first.stack = 'Error: Push failed\n at firstOperation';
    second.stack = 'Error: Push failed\n at secondOperation';
    const push = vi.fn<(updates: RawUpdate[]) => Promise<boolean>>();
    push.mockRejectedValue(first);
    const wal = new WALSyncer(store, push, 'wal-telemetry-test');
    await wal.append(new Uint8Array([1]));
    await expect(wal.flush()).rejects.toBe(first);
    await expect(wal.flush()).rejects.toBe(first);
    push.mockRejectedValue(second);
    await expect(wal.flush()).rejects.toBe(second);
    await expect(wal.flush()).rejects.toBe(second);

    const errors = log.mock.calls.filter(([entry]) => entry.level === 'error');
    expect(errors.map(([entry]) => entry.context.misc?.errStack)).toEqual([
      first.stack,
      second.stack,
    ]);
  });

  it('by default sends an update only once its store write lands', async () => {
    const live = new MockLiveSyncSource();
    const { wal, walStore } = makeWAL(live);
    await wal.ready();
    const update = new Uint8Array([1, 2, 3]);

    walStore.pause();
    const appended = wal.append(update);
    await wal.pendingFlush;
    expect(live.pushUpdate).not.toHaveBeenCalled();

    walStore.resume();
    await appended;
    await wal.flushPending();
    expect(live.pushUpdate).toHaveBeenCalledExactlyOnceWith([update]);
    expect(await undeliveredCount(walStore)).toBe(0);
  });

  it('by default does not send an update whose store write fails', async () => {
    const live = new MockLiveSyncSource();
    const { wal, walStore } = makeWAL(live);
    await wal.ready();
    const failure = new DOMException('Quota exceeded', 'QuotaExceededError');
    vi.spyOn(walStore, 'append').mockRejectedValueOnce(failure);

    await expect(wal.append(new Uint8Array([1]))).rejects.toBe(failure);
    await wal.flushPending();
    expect(live.pushUpdate).not.toHaveBeenCalled();
  });

  it('with sendBeforeStored, sends an update before its store write finishes, and marks it delivered after', async () => {
    const live = new MockLiveSyncSource();
    const walStore = new MockWALStore<RawUpdate>();
    const wal = new WALSyncer(walStore, (u) => live.pushUpdate(u), undefined, {
      sendBeforeStored: true,
    });
    await wal.ready();
    const update = new Uint8Array([1, 2, 3]);

    walStore.pause(); // a slow disk
    const appended = wal.append(update);
    await vi.waitFor(() =>
      expect(live.pushUpdate).toHaveBeenCalledExactlyOnceWith([update])
    );
    expect(await walStore.count()).toBe(0); // still writing

    walStore.resume();
    await appended;
    await wal.flushPending();
    expect(await walStore.count()).toBe(1); // kept for replay
    expect(await undeliveredCount(walStore)).toBe(0); // but marked delivered
  });

  it('with sendBeforeStored, still sends an update whose store write fails', async () => {
    const live = new MockLiveSyncSource();
    const walStore = new MockWALStore<RawUpdate>();
    const wal = new WALSyncer(walStore, (u) => live.pushUpdate(u), undefined, {
      sendBeforeStored: true,
    });
    await wal.ready();
    const failure = new DOMException('Quota exceeded', 'QuotaExceededError');
    vi.spyOn(walStore, 'append').mockRejectedValueOnce(failure);

    await expect(wal.append(new Uint8Array([1]))).rejects.toBe(failure);
    await wal.flushPending();

    expect(live.pushUpdate).toHaveBeenCalledExactlyOnceWith([
      new Uint8Array([1]),
    ]);
  });

  it('keeps undelivered when live fails', async () => {
    const live = new MockLiveSyncSource();
    live.setPushResult(false);
    const { wal, walStore } = makeWAL(live);

    await wal.append(new Uint8Array([1, 2, 3]));
    await wal.pendingFlush;

    expect(live.pushUpdate).toHaveBeenCalledOnce();
    expect(await undeliveredCount(walStore)).toBe(1);
  });

  it('batches updates appended while a push is in flight, in order', async () => {
    const live = new MockLiveSyncSource();
    const { wal, walStore } = makeWAL(live);
    const { resolve } = live.holdNextPush();

    await wal.append(new Uint8Array([1]));
    await vi.waitFor(() => expect(live.pushUpdate).toHaveBeenCalledOnce());
    await wal.append(new Uint8Array([2]));
    await wal.append(new Uint8Array([3]));
    live.setPushResult(true);
    resolve(true);
    await wal.flushPending();

    expect(live.pushUpdate.mock.calls).toEqual([
      [[new Uint8Array([1])]],
      [[new Uint8Array([2]), new Uint8Array([3])]],
    ]);
    expect(await undeliveredCount(walStore)).toBe(0);
  });

  it('keeps all updates undelivered when the batch push fails, and resends them in order', async () => {
    const live = new MockLiveSyncSource();
    live.setPushResult(false);
    const { wal, walStore } = makeWAL(live);

    await wal.append(new Uint8Array([1]));
    await wal.append(new Uint8Array([2]));
    await wal.append(new Uint8Array([3]));
    await wal.flushPending();
    expect(await undeliveredCount(walStore)).toBe(3);

    live.setPushResult(true);
    await wal.flushPending();
    expect(live.pushUpdate.mock.calls.at(-1)).toEqual([
      [new Uint8Array([1]), new Uint8Array([2]), new Uint8Array([3])],
    ]);
    expect(await undeliveredCount(walStore)).toBe(0);
  });

  it('replays what an earlier session left unsent before new updates', async () => {
    const live = new MockLiveSyncSource();
    const walStore = new MockWALStore<RawUpdate>();
    // A tab that reloaded (or crashed) before these were acked.
    walStore.seedEntry(new Uint8Array([1]), Date.now() - 60_000);
    walStore.seedEntry(new Uint8Array([2]), Date.now() - 30_000);
    walStore.seedEntry(new Uint8Array([0]), Date.now() - 90_000, true);
    const { wal } = makeTestWAL(live, walStore);

    await wal.append(new Uint8Array([3]));
    await wal.flushPending();

    expect(live.pushUpdate.mock.calls.flat(1)).toEqual([
      [new Uint8Array([1]), new Uint8Array([2]), new Uint8Array([3])],
    ]);
    expect(await undeliveredCount(walStore)).toBe(0);
  });

  it('sends what another tab on the document left unsent once it has written', async () => {
    const live = new MockLiveSyncSource();
    const walStore = new MockWALStore<RawUpdate>();
    const { wal } = makeTestWAL(live, walStore);
    await wal.append(new Uint8Array([1]));
    await wal.flushPending();

    // Another tab writes to the shared store, then closes before sending.
    await walStore.append(new Uint8Array([9]));
    wal.noteOtherWriters();
    await wal.append(new Uint8Array([2]));
    await wal.flushPending();

    expect(live.pushUpdate.mock.calls.at(-1)).toEqual([
      [new Uint8Array([9]), new Uint8Array([2])],
    ]);
    expect(await undeliveredCount(walStore)).toBe(0);
  });

  it('reads the store again after a failed push, without resending its own entries twice', async () => {
    const live = new MockLiveSyncSource();
    live.setPushResult(false);
    const walStore = new MockWALStore<RawUpdate>();
    const { wal } = makeTestWAL(live, walStore);
    await wal.append(new Uint8Array([1]));
    await wal.pendingFlush;
    await walStore.append(new Uint8Array([9])); // a tab that closed meanwhile

    live.setPushResult(true);
    await wal.flushPending();

    expect(live.pushUpdate.mock.calls.at(-1)).toEqual([
      [new Uint8Array([9]), new Uint8Array([1])],
    ]);
    expect(await undeliveredCount(walStore)).toBe(0);
  });

  it('retries flush on reconnect', async () => {
    const live = new MockLiveSyncSource();
    live.setPushResult(false);
    const { wal, walStore } = makeWAL(live);

    await wal.append(new Uint8Array([1, 2, 3]));
    await wal.flushPending();

    live.setPushResult(true);
    live.emit({
      type: 'reconnect',
      snapshot: new Uint8Array(),
      awareness: new Uint8Array(),
    });
    await wal.flushPending();

    expect(await undeliveredCount(walStore)).toBe(0);
  });

  it('records one delivery outage across repeated failures and ends it on recovery', async () => {
    const span: Span = {
      span: (() => span) as Span['span'],
      run: (operation) => operation(),
      setAttr: vi.fn(),
      event: vi.fn(),
      error: vi.fn(),
      traceparent: () => undefined,
      injectTraceHeaders: vi.fn(),
      end: vi.fn(),
    };
    const spanSpy = vi.spyOn(Telemetry, 'span').mockReturnValue(span as never);
    const store = new MockWALStore<RawUpdate>();
    let delivered = false;
    const push = vi.fn(async () => delivered);
    const wal = new WALSyncer(store, push, 'wal-telemetry-test');

    await wal.append(new Uint8Array([1]));
    await wal.pendingFlush;
    await wal.append(new Uint8Array([2]));
    await wal.pendingFlush;

    expect(spanSpy).toHaveBeenCalledTimes(1);
    expect(spanSpy).toHaveBeenCalledWith('wal.delivery_outage');
    expect(span.error).toHaveBeenCalledOnce();
    expect(span.end).not.toHaveBeenCalled();

    delivered = true;
    await wal.flush();

    expect(span.event).toHaveBeenCalledWith('wal.ack.confirmed', {
      'wal.delivered': 2,
    });
    expect(span.setAttr).toHaveBeenCalledWith('outcome', 'recovered');
    expect(span.end).toHaveBeenCalledOnce();
  });

  it('flushes updates that arrived during an in-flight flush', async () => {
    const live = new MockLiveSyncSource();
    const { wal, walStore } = makeWAL(live);
    const { resolve } = live.holdNextPush();

    await wal.append(new Uint8Array([1]));
    await vi.waitFor(() => expect(live.pushUpdate).toHaveBeenCalledOnce());

    live.setPushResult(true);
    await wal.append(new Uint8Array([2]));

    resolve(true);
    await wal.flushPending();

    expect(live.pushUpdate).toHaveBeenCalledTimes(2);
    expect(await undeliveredCount(walStore)).toBe(0);
  });

  it('does not run concurrent flushes', async () => {
    const live = new MockLiveSyncSource();
    const { wal, walStore } = makeWAL(live);
    const { resolve } = live.holdNextPush();

    await wal.append(new Uint8Array([1]));
    await wal.append(new Uint8Array([2]));

    expect(live.pushUpdate).toHaveBeenCalledOnce();

    resolve(true);
    await wal.flushPending();

    expect(await undeliveredCount(walStore)).toBe(0);
  });

  it('does not re-push entries that are already delivered', async () => {
    const live = new MockLiveSyncSource();
    const { wal, walStore } = makeWAL(live);

    await wal.append(new Uint8Array([1]));
    await wal.flushPending();
    expect(await undeliveredCount(walStore)).toBe(0);

    // Trigger flush when everything is already delivered — should be a no-op.
    const callsBefore = live.pushUpdate.mock.calls.length;
    expect(callsBefore).toBe(1); // pushed once during the first flush
    await wal.flush();
    expect(live.pushUpdate.mock.calls.length).toBe(callsBefore);
  });

  it('does not push when the WAL is empty', async () => {
    const live = new MockLiveSyncSource();
    const { wal } = makeWAL(live);

    await wal.flush();
    expect(live.pushUpdate).not.toHaveBeenCalled();
  });

  it('pruneDelivered drops delivered entries and keeps undelivered ones', async () => {
    const live = new MockLiveSyncSource();
    const { wal, walStore } = makeWAL(live);

    // First batch: succeeds -> entries 1 and 2 marked delivered.
    await wal.append(new Uint8Array([1]));
    await wal.append(new Uint8Array([2]));
    await wal.flushPending();

    // Second batch: fails -> entry 3 stays undelivered.
    live.setPushResult(false);
    await wal.append(new Uint8Array([3]));
    await wal.flushPending();

    expect(await walStore.count()).toBe(3);
    expect(await undeliveredCount(walStore)).toBe(1);

    await wal.pruneDelivered();
    expect(await walStore.count()).toBe(1); // entry 3 survives
    expect(await undeliveredCount(walStore)).toBe(1);
  });

  it('pruneDelivered does not drop undelivered entries', async () => {
    const live = new MockLiveSyncSource();
    live.setPushResult(false);
    const { wal, walStore } = makeWAL(live);

    await wal.append(new Uint8Array([1]));
    await wal.flushPending();

    expect(await undeliveredCount(walStore)).toBe(1);

    await wal.pruneDelivered();
    expect(await walStore.count()).toBe(1); // undelivered entry survives prune
  });

  it('sends edits left unsent long ago, oldest first, and reports their age', async () => {
    const log = vi.spyOn(logger, 'logSyncService').mockImplementation(() => {});
    const store = new MockWALStore<RawUpdate>();
    const now = Date.now();
    store.seedEntry(new Uint8Array([1]), now - 400 * DAY_MS);
    store.seedEntry(new Uint8Array([2]), now - 8 * DAY_MS);
    store.seedEntry(new Uint8Array([3]), now - 60_000);
    const push = vi.fn(async (_updates: RawUpdate[]) => true);

    const wal = new WALSyncer(store, push, 'wal-telemetry-test');
    await wal.flushPending();

    expect(push).toHaveBeenCalledExactlyOnceWith([
      new Uint8Array([1]),
      new Uint8Array([2]),
      new Uint8Array([3]),
    ]);
    expect(await undeliveredCount(store)).toBe(0);
    const [report] = log.mock.calls
      .map(([entry]) => entry)
      .filter((entry) => entry.message.includes('left by another session'));
    expect(report?.context.misc).toMatchObject({ 'wal.backlog': 3 });
    expect(
      report?.context.misc?.['wal.oldest_entry_age_ms']
    ).toBeGreaterThanOrEqual(400 * DAY_MS);
  });

  it('keeps old unsent edits while they cannot be delivered', async () => {
    const store = new MockWALStore<RawUpdate>();
    store.seedEntry(new Uint8Array([1]), Date.now() - 400 * DAY_MS);
    const wal = new WALSyncer(store, async () => false);

    await wal.flushPending();
    await wal.pruneDelivered(); // the snapshot tick

    expect(await undeliveredCount(store)).toBe(1);
  });
});
