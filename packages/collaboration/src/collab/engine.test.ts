import { type InferType, SyncDirection, schema } from '@loro-mirror/core';
import { Telemetry } from '@rox-one/observability';
import { LoroDoc } from 'loro-crdt';
import { err, ok, ResultAsync } from 'neverthrow';
import { createRoot } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createAwareness } from './awareness';
import { SyncEngine } from './engine';
import { LoroManager, LoroManagerError, LoroStateTag } from './manager';
import type { RawUpdate } from './shared';
import { createNoopLiveSyncSource } from './source';
import {
  MockChatter,
  MockLiveSyncSource,
  MockLoroManager,
  MockSnapshotStore,
  MockWALStore,
  makeTestWAL,
} from './testing';
import { InMemoryWALStore, WALSyncer } from './wal';

const emptySnapshot = () => new LoroDoc().export({ mode: 'snapshot' });

function makeAwareness() {
  return {
    local: () => undefined,
    updateLocalAwareness: vi.fn(),
    getEncodedLocalAwareness: vi.fn(() => new Uint8Array()),
    importRemoteAwareness: vi.fn(),
  } as any;
}

describe('SyncEngine health telemetry', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.useRealTimers();
  });

  it('times only actual export, bounds samples, and preserves persistence when telemetry throws', async () => {
    vi.useFakeTimers();
    vi.spyOn(Math, 'random').mockReturnValueOnce(0);
    const sample = vi
      .spyOn(Telemetry, 'recordAnonymousSample')
      .mockImplementationOnce(() => {
        throw new Error('synthetic exporter failure');
      });
    const source = new MockLiveSyncSource();
    const { wal } = makeTestWAL(source);
    const manager = new MockLoroManager();
    const doc = new LoroDoc();
    vi.spyOn(manager, 'doc', 'get').mockReturnValue(doc);
    let exportCpuMs = 0;
    vi.spyOn(performance, 'now').mockImplementation(
      () => Date.now() + exportCpuMs
    );
    const snapshot = new Uint8Array([1, 2, 3]);
    const exportSnapshot = vi
      .spyOn(doc, 'export')
      .mockImplementationOnce(() => {
        exportCpuMs += 35;
        return snapshot;
      })
      .mockImplementation(() => snapshot);
    const snapshotStore = new MockSnapshotStore<RawUpdate>();
    const save = vi.spyOn(snapshotStore, 'save');
    const prune = vi.spyOn(wal, 'pruneDelivered');
    const engine = new SyncEngine({
      loroManager: manager,
      awareness: makeAwareness(),
      syncs: { wal, live: source },
      bindings: { onRemoteState: () => {} },
      snapshotStore,
    });

    engine.start();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(sample).toHaveBeenNthCalledWith(1, 'collab.snapshot.export', {
      'collab.snapshot.export.outcome': 'exported',
      'collab.snapshot.export.elapsed_bucket': '10_to_49ms',
      'collab.engine.sample_rate': 0.05,
    });
    expect(save).toHaveBeenCalledWith(snapshot);
    expect(prune).toHaveBeenCalledOnce();

    await vi.advanceTimersByTimeAsync(55_000);
    expect(sample).toHaveBeenCalledOnce();
    const savesBeforeFailure = save.mock.calls.length;
    exportSnapshot.mockImplementationOnce(() => {
      exportCpuMs += 300;
      throw new Error('synthetic snapshot detail');
    });
    await vi.advanceTimersByTimeAsync(5_000);
    expect(sample).toHaveBeenNthCalledWith(2, 'collab.snapshot.export', {
      'collab.snapshot.export.outcome': 'failed',
      'collab.snapshot.export.elapsed_bucket': '250_to_999ms',
      'collab.engine.sample_rate': 0.05,
    });
    expect(save).toHaveBeenCalledTimes(savesBeforeFailure);
    expect(prune).toHaveBeenCalledTimes(savesBeforeFailure);

    save.mockRejectedValueOnce(new Error('synthetic disk failure'));
    await vi.advanceTimersByTimeAsync(60_000);
    expect(sample).toHaveBeenNthCalledWith(3, 'collab.snapshot.export', {
      'collab.snapshot.export.outcome': 'exported',
      'collab.snapshot.export.elapsed_bucket': 'under_10ms',
      'collab.engine.sample_rate': 0.05,
    });
    await vi.advanceTimersByTimeAsync(180_000);
    expect(sample).toHaveBeenCalledTimes(4);
    expect(exportSnapshot).toHaveBeenCalledTimes(61);
    engine.stop();
    wal.destroy();
  });

  it('counts writable local Loro batches across a reset and reports once at owner stop', async () => {
    const sample = vi.spyOn(Telemetry, 'recordAnonymousSample');
    vi.spyOn(Math, 'random').mockReturnValueOnce(0);
    let elapsed = 0;
    vi.spyOn(performance, 'now').mockImplementation(() => elapsed);
    const source = new MockLiveSyncSource();
    const { wal } = makeTestWAL(source);
    const manager = new MockLoroManager();
    const doc = new LoroDoc();
    vi.spyOn(manager, 'doc', 'get').mockReturnValue(doc);
    let readonly = false;
    const engine = new SyncEngine({
      loroManager: manager,
      awareness: makeAwareness(),
      syncs: { wal, live: source },
      bindings: { onRemoteState: () => {} },
      readonly: () => readonly,
    });

    engine.start();
    doc.getText('synthetic').insert(0, 'before reset');
    doc.commit();
    await engine.reset(() =>
      ResultAsync.fromSafePromise(Promise.resolve(emptySnapshot()))
    );
    expect(sample).not.toHaveBeenCalled();
    expect(engine.isRunning).toBe(true);

    const remote = new LoroDoc();
    remote.getText('synthetic').insert(0, 'remote');
    doc.import(remote.export({ mode: 'snapshot' }));
    doc.getText('synthetic').insert(0, 'after reset');
    doc.commit();
    readonly = true;
    doc.getText('synthetic').insert(0, 'readonly');
    doc.commit();
    source.emit({
      type: 'reconnect',
      snapshot: emptySnapshot(),
      awareness: new Uint8Array(),
    });
    elapsed = 15_000;
    engine.stop();
    engine.stop();
    await wal.flushPending();
    expect(sample).toHaveBeenCalledExactlyOnceWith('collab.engine.window', {
      'collab.engine.elapsed_bucket': '10_to_59s',
      'collab.engine.local_batches_per_minute_bucket': '1_to_9',
      'collab.engine.reconnect_count_bucket': 'one',
      'collab.engine.reset_count_bucket': 'one',
      'collab.engine.sample_rate': 0.05,
    });
    wal.destroy();
  });

  it.each([0, 1])(
    'reports idle windows only for sampled engines (%s)',
    (random) => {
      const sample = vi.spyOn(Telemetry, 'recordAnonymousSample');
      vi.spyOn(Math, 'random').mockReturnValueOnce(random);
      const source = new MockLiveSyncSource();
      const { wal } = makeTestWAL(source);
      const engine = new SyncEngine({
        loroManager: new MockLoroManager(),
        awareness: makeAwareness(),
        syncs: { wal, live: source },
        bindings: { onRemoteState: () => {} },
      });
      engine.start();
      engine.stop();
      if (random === 0) {
        expect(sample).toHaveBeenCalledExactlyOnceWith('collab.engine.window', {
          'collab.engine.elapsed_bucket': 'under_10s',
          'collab.engine.local_batches_per_minute_bucket': 'none',
          'collab.engine.reconnect_count_bucket': 'none',
          'collab.engine.reset_count_bucket': 'none',
          'collab.engine.sample_rate': 0.05,
        });
      } else {
        expect(sample).not.toHaveBeenCalled();
      }
      wal.destroy();
    }
  );
});

describe('SyncEngine', () => {
  it.each(['snapshot', 'manager'] as const)(
    'does not replace or restart a stopped owner during %s recovery',
    async (phase) => {
      const source = new MockLiveSyncSource();
      const { wal } = makeTestWAL(source);
      const manager = new MockLoroManager();
      const entered = Promise.withResolvers<void>();
      const release = Promise.withResolvers<void>();
      const snapshot = emptySnapshot();
      if (phase === 'snapshot')
        source.requestSnapshot.mockImplementationOnce(() =>
          ResultAsync.fromSafePromise(
            (async () => {
              entered.resolve();
              await release.promise;
              return snapshot;
            })()
          )
        );
      else
        manager.reset.mockImplementationOnce(async () => {
          entered.resolve();
          await release.promise;
          return ok(undefined);
        });
      const engine = new SyncEngine({
        loroManager: manager,
        awareness: makeAwareness(),
        syncs: { wal, live: source },
        bindings: { onRemoteState: () => {} },
      });
      engine.start();
      const resetting = engine.reset();
      await entered.promise;
      engine.stop();
      release.resolve();
      await resetting;
      expect(engine.isRunning).toBe(false);
      expect(manager.reset).toHaveBeenCalledTimes(phase === 'snapshot' ? 0 : 1);
      wal.destroy();
    }
  );
  it('does not import a queued remote packet after its document owner stops', async () => {
    const source = new MockLiveSyncSource();
    const { wal } = makeTestWAL(source);
    const manager = new MockLoroManager();
    const entered = Promise.withResolvers<void>();
    const release = Promise.withResolvers<void>();
    manager.syncToLoro.mockImplementationOnce(async () => {
      entered.resolve();
      await release.promise;
      return ok(undefined);
    });
    const engine = new SyncEngine({
      loroManager: manager,
      awareness: makeAwareness(),
      syncs: { wal, live: source },
      bindings: { onRemoteState: () => {} },
    });
    engine.start();
    const write = engine.syncStateToLoro({});
    await entered.promise;
    source.emit({ type: 'update', update: new Uint8Array([1, 2, 3]) });
    engine.stop();
    release.resolve();
    await write;
    expect(manager.importUpdate).not.toHaveBeenCalled();
    wal.destroy();
  });
  it('builds a queued write from the state stored when its turn comes', async () => {
    const source = new MockLiveSyncSource();
    const { wal } = makeTestWAL(source);
    const manager = new MockLoroManager();
    const entered = Promise.withResolvers<void>();
    const release = Promise.withResolvers<void>();
    manager.syncToLoro.mockImplementationOnce(async () => {
      entered.resolve();
      await release.promise;
      return ok(undefined);
    });
    const engine = new SyncEngine({
      loroManager: manager,
      awareness: makeAwareness(),
      syncs: { wal, live: source },
      bindings: { onRemoteState: () => {} },
    });
    engine.start();
    const first = engine.syncStateToLoro({ written: 'first' });
    await entered.promise;
    const build = vi.fn((stored: unknown) => ({ builtOn: stored }));
    const second = engine.syncStateToLoro(build as never);
    manager.state = {
      state: { written: 'first' },
      metadata: { direction: 'TO_LORO' },
    } as never;
    expect(build).not.toHaveBeenCalled();

    release.resolve();
    await Promise.all([first, second]);

    expect(build).toHaveBeenCalledWith({ written: 'first' });
    expect(manager.syncToLoro).toHaveBeenLastCalledWith({
      builtOn: { written: 'first' },
    });
    wal.destroy();
  });
  it('registers peer id and calls onRunningChange(true) on start', () => {
    const source = new MockLiveSyncSource();
    const manager = new MockLoroManager();
    const onRunningChange = vi.fn();
    const { wal } = makeTestWAL(source);
    const engine = new SyncEngine({
      loroManager: manager,
      awareness: makeAwareness(),
      syncs: { wal, live: source },
      bindings: { onRemoteState: vi.fn() },
      readonly: () => false,
      onRunningChange,
    });

    const started = engine.start();

    expect(started).toBe(true);
    expect(source.registerPeerId).toHaveBeenCalledWith(BigInt(1));
    expect(engine.isRunning).toBe(true);
    expect(onRunningChange).toHaveBeenCalledWith(true);
  });

  it('forwards every local update to the wal only', async () => {
    const source = new MockLiveSyncSource();
    const { wal } = makeTestWAL(source);
    const appendSpy = vi.spyOn(wal, 'append');
    const manager = new MockLoroManager();
    const engine = new SyncEngine({
      loroManager: manager,
      awareness: makeAwareness(),
      syncs: { wal, live: source },
      bindings: { onRemoteState: vi.fn() },
    });

    engine.start();
    const update = new Uint8Array([1, 2, 3]);
    manager.triggerLocalUpdate(update);

    await vi.waitFor(() => expect(appendSpy).toHaveBeenCalledWith(update));
    expect(source.pushUpdate).not.toHaveBeenCalled();
  });

  describe('integration with WAL', () => {
    it('local edit is persisted to WAL and delivered to live', async () => {
      const live = new MockLiveSyncSource();
      const { wal, walStore } = makeTestWAL(live);
      const manager = new MockLoroManager();
      const engine = new SyncEngine({
        loroManager: manager,
        awareness: makeAwareness(),
        syncs: { wal, live },
        bindings: { onRemoteState: vi.fn() },
      });

      engine.start();
      const update = new Uint8Array([1, 2, 3]);
      manager.triggerLocalUpdate(update);

      await vi.waitFor(async () => {
        expect(live.pushUpdate).toHaveBeenCalledOnce();
        const entries = await walStore.getAll();
        expect(entries.every((e) => e.delivered)).toBe(true);
      });
    });

    it('local edit stays in WAL when live is down, clears on reconnect', async () => {
      const live = new MockLiveSyncSource();
      live.setPushResult(false);
      const { wal, walStore } = makeTestWAL(live);
      const manager = new MockLoroManager();
      const engine = new SyncEngine({
        loroManager: manager,
        awareness: makeAwareness(),
        syncs: { wal, live },
        bindings: { onRemoteState: vi.fn() },
      });

      engine.start();
      manager.triggerLocalUpdate(new Uint8Array([1, 2, 3]));
      await vi.waitFor(async () => {
        const entries = await walStore.getAll();
        expect(entries.filter((e) => !e.delivered).length).toBe(1);
      });
      await wal.pendingFlush;

      live.setPushResult(true);
      live.emit({
        type: 'reconnect',
        snapshot: emptySnapshot(),
        awareness: new Uint8Array(),
      });
      await vi.waitFor(async () => {
        const entries = await walStore.getAll();
        expect(entries.every((e) => e.delivered)).toBe(true);
      });
    });
  });

  describe('cross-replica chatter', () => {
    it('broadcasts local updates to the chatter', async () => {
      const source = new MockLiveSyncSource();
      const { wal } = makeTestWAL(source);
      const manager = new MockLoroManager();
      const chatter = new MockChatter();
      const engine = new SyncEngine({
        loroManager: manager,
        awareness: makeAwareness(),
        syncs: { wal, live: source },
        bindings: { onRemoteState: vi.fn() },
        makeChatter: () => chatter,
      });

      engine.start();
      const update = new Uint8Array([1, 2, 3]);
      manager.triggerLocalUpdate(update);

      await vi.waitFor(() =>
        expect(chatter.posted).toContainEqual({ type: 'update', data: update })
      );
    });

    it('applies updates received from another replica', async () => {
      const source = new MockLiveSyncSource();
      const { wal } = makeTestWAL(source);
      const manager = new MockLoroManager();
      const chatter = new MockChatter();
      const engine = new SyncEngine({
        loroManager: manager,
        awareness: makeAwareness(),
        syncs: { wal, live: source },
        bindings: { onRemoteState: vi.fn() },
        makeChatter: () => chatter,
      });

      engine.start();
      const update = new Uint8Array([4, 5, 6]);
      chatter.receive({ type: 'update', data: update });

      await vi.waitFor(() =>
        expect(manager.importUpdate).toHaveBeenCalledWith(update)
      );
    });

    it('stops listening to the chatter on stop', () => {
      const source = new MockLiveSyncSource();
      const { wal } = makeTestWAL(source);
      const manager = new MockLoroManager();
      const chatter = new MockChatter();
      const engine = new SyncEngine({
        loroManager: manager,
        awareness: makeAwareness(),
        syncs: { wal, live: source },
        bindings: { onRemoteState: vi.fn() },
        makeChatter: () => chatter,
      });

      engine.start();
      engine.stop();
      chatter.receive({ type: 'update', data: new Uint8Array([7]) });

      expect(chatter.closed).toBe(true);
      expect(manager.importUpdate).not.toHaveBeenCalled();
    });
  });

  it('does not start when manager is not initialized', () => {
    const source = new MockLiveSyncSource();
    const { wal } = makeTestWAL(source);
    const engine = new SyncEngine({
      loroManager: new MockLoroManager(false),
      awareness: makeAwareness(),
      syncs: { wal, live: source },
      bindings: { onRemoteState: vi.fn() },
    });

    const started = engine.start();

    expect(started).toBe(false);
    expect(source.registerPeerId).not.toHaveBeenCalled();
  });

  it('skips convergence payloads with zero bytes (noop live source)', async () => {
    // Non-propagating AI edit sessions run the engine over a noop live
    // source whose requestUpdatesSince/requestSnapshot answer with an empty
    // Uint8Array — not a valid Loro payload. Startup convergence must skip
    // it rather than import → throw → reset in a loop.
    const live = createNoopLiveSyncSource('doc-1');
    const wal = new WALSyncer<RawUpdate>(
      new MockWALStore<RawUpdate>(),
      (updates) => live.pushUpdate(updates)
    );
    const manager = new MockLoroManager();
    const engine = new SyncEngine({
      loroManager: manager,
      awareness: makeAwareness(),
      syncs: { wal, live },
      bindings: { onRemoteState: vi.fn() },
    });

    engine.start();
    await new Promise((resolve) => setTimeout(resolve));

    expect(manager.importUpdate).not.toHaveBeenCalled();
    expect(manager.reset).not.toHaveBeenCalled();
    expect(engine.isRunning).toBe(true);
    engine.stop();
    wal.destroy();
  });

  it('converges instead of resetting when a remote update is causally pending', async () => {
    const source = new MockLiveSyncSource();
    const { wal } = makeTestWAL(source);
    const manager = new MockLoroManager();
    const engine = new SyncEngine({
      loroManager: manager,
      awareness: makeAwareness(),
      syncs: { wal, live: source },
      bindings: { onRemoteState: vi.fn() },
    });

    engine.start();
    // Let the startup convergence fully settle, so the pending-triggered
    // convergence below isn't coalesced onto it.
    await new Promise((resolve) => setTimeout(resolve));

    manager.importUpdate.mockReturnValueOnce(
      err([{ code: LoroManagerError.ImportPending, message: 'pending' }])
    );
    source.emit({ type: 'update', update: new Uint8Array([9]) });

    // A pending import triggers a fresh convergence, not a reset.
    await vi.waitFor(() =>
      expect(source.requestUpdatesSince).toHaveBeenCalledTimes(2)
    );
    expect(manager.reset).not.toHaveBeenCalled();
    expect(source.requestSnapshot).not.toHaveBeenCalled();
  });

  it('runs a fresh convergence for a reconnect that arrives mid-flight', async () => {
    const source = new MockLiveSyncSource();
    const firstRequest = Promise.withResolvers<Uint8Array<ArrayBuffer>>();
    source.requestUpdatesSince.mockReturnValueOnce(
      ResultAsync.fromSafePromise(firstRequest.promise)
    );
    const { wal } = makeTestWAL(source);
    const manager = new MockLoroManager();
    const engine = new SyncEngine({
      loroManager: manager,
      awareness: makeAwareness(),
      syncs: { wal, live: source },
      bindings: { onRemoteState: vi.fn() },
    });

    engine.start();
    expect(source.requestUpdatesSince).toHaveBeenCalledOnce();

    // Reconnect while the startup convergence is still in flight: coalesced
    // for now, but a fresh pass must follow once the in-flight one settles.
    source.emit({
      type: 'reconnect',
      snapshot: emptySnapshot(),
      awareness: new Uint8Array(),
    });
    expect(source.requestUpdatesSince).toHaveBeenCalledOnce();

    firstRequest.resolve(new Uint8Array());
    await vi.waitFor(() =>
      expect(source.requestUpdatesSince).toHaveBeenCalledTimes(2)
    );
  });

  it('does not apply a late startup convergence response after stop', async () => {
    const source = new MockLiveSyncSource();
    const pendingUpdate = Promise.withResolvers<Uint8Array<ArrayBuffer>>();
    source.requestUpdatesSince.mockReturnValueOnce(
      ResultAsync.fromSafePromise(pendingUpdate.promise)
    );
    const { wal } = makeTestWAL(source);
    const manager = new MockLoroManager();
    const engine = new SyncEngine({
      loroManager: manager,
      awareness: makeAwareness(),
      syncs: { wal, live: source },
      bindings: { onRemoteState: vi.fn() },
    });

    engine.start();
    expect(source.requestUpdatesSince).toHaveBeenCalledOnce();
    engine.stop();

    pendingUpdate.resolve(new Uint8Array([1, 2, 3]));
    await pendingUpdate.promise;
    await Promise.resolve();

    expect(manager.importUpdate).not.toHaveBeenCalled();
  });
});

describe('queued remote state delivery', () => {
  const protocol = schema({
    root: schema.LoroMap({
      remote: schema.String({ required: false }),
      first: schema.String({ required: false }),
      second: schema.String({ required: false }),
    }),
  });

  it.each([
    'captured writes',
    'readonly',
    'throw',
    'write error',
    'restart',
    'reset',
    'missing dependency',
    'capture after import',
  ])('preserves native remote operations with %s', async (mode) => {
    const seed = new LoroDoc();
    seed.getMap('root').set('remote', 'initial');
    seed.getMap('root').set('first', 'initial');
    seed.getMap('root').set('second', 'initial');
    seed.commit();
    const manager = new LoroManager(protocol, {
      documentId: 'captured-state',
      ownsTelemetry: false,
    });
    expect(
      (
        await manager.initializeFromSnapshot(seed.export({ mode: 'snapshot' }))
      ).isOk()
    ).toBe(true);
    const peer = seed.fork();
    const initial = peer.oplogVersion();
    peer.getMap('root').set('remote', 'incoming');
    peer.commit();
    const firstPacket = peer.export({ mode: 'update', from: initial });
    const dependency = peer.oplogVersion();
    peer.getMap('root').set('second', 'peer');
    peer.commit();
    const secondPacket = peer.export({ mode: 'update', from: dependency });
    const source = new MockLiveSyncSource();
    source.pushUpdate.mockImplementation(async (updates) => {
      for (const update of updates) peer.import(update);
      return true;
    });
    source.requestSnapshot.mockImplementation(() =>
      ResultAsync.fromSafePromise(
        Promise.resolve(peer.export({ mode: 'snapshot' }))
      )
    );
    source.requestUpdatesSince
      .mockImplementationOnce(() =>
        ResultAsync.fromSafePromise(Promise.resolve(new Uint8Array()))
      )
      .mockImplementation(() =>
        ResultAsync.fromSafePromise(
          Promise.resolve(peer.export({ mode: 'update' }))
        )
      );
    const { wal } = makeTestWAL(source);
    const entered = Promise.withResolvers<void>();
    const release = Promise.withResolvers<void>();
    const captured = Promise.withResolvers<void>();
    const delivered = Promise.withResolvers<void>();
    const restarted = Promise.withResolvers<void>();
    const writes: Promise<void>[] = [];
    let readonly = false;
    let starts = 0;
    let writeCount = 0;
    let view: InferType<typeof protocol> = {
      root: { remote: 'initial', first: 'initial', second: 'initial' },
    };
    const received: (typeof view)[] = [];
    let expectedFirst = 'second';
    if (mode === 'restart') expectedFirst = 'third';
    else if (['readonly', 'throw', 'reset', 'write error'].includes(mode))
      expectedFirst = 'first';
    const nativeWrite = manager.syncToLoro.bind(manager);
    const nativeImport = manager.importUpdate.bind(manager);
    const reset = vi.spyOn(manager, 'reset');
    const imports: RawUpdate[] = [];
    const owner = createRoot((dispose) => {
      const awareness = createAwareness(manager.peerIdStr, 'viewer', {
        encode: (value: string) => value,
        decode: (value: string) => value,
      });
      const engine = new SyncEngine({
        loroManager: manager,
        awareness,
        syncs: { wal, live: source },
        readonly: () => readonly,
        onRunningChange: (running) => {
          if (running && ++starts === 2) restarted.resolve();
        },
        bindings: {
          onRemoteState: (state) => {
            view = structuredClone(state);
            received.push(view);
            if (
              view.root.first === expectedFirst &&
              view.root.remote === 'incoming' &&
              view.root.second === 'peer'
            )
              delivered.resolve();
          },
        },
      });
      const off = manager.onStateChange((state) => engine.onStateUpdate(state));
      manager.syncToLoro = async (state) => {
        writeCount++;
        if (mode === 'write error' && writeCount === 2)
          return err([
            { code: LoroManagerError.SyncFailed, message: 'write failed' },
          ]);
        const result = await nativeWrite(state);
        if (writeCount === 1 && mode !== 'capture after import') {
          entered.resolve();
          await release.promise;
        }
        return result;
      };
      manager.importUpdate = (update) => {
        imports.push(update);
        const result = nativeImport(update);
        if (mode === 'capture after import')
          queueMicrotask(() => {
            // Like an editor snapshot, this copies only the last delivered
            // view. A projection queued behind this capture would be too late.
            view = { root: { ...view.root, first: 'second' } };
            writes.push(engine.syncStateToLoro(structuredClone(view)));
            captured.resolve();
          });
        return result;
      };
      return { engine, off, dispose };
    });

    let importsBeforeRelease: Uint8Array[] = [];
    try {
      owner.engine.start();
      if (mode === 'capture after import') {
        source.emit({
          type: 'update',
          update: peer.export({ mode: 'update' }),
        });
        await captured.promise;
      } else {
        writes.push(
          owner.engine.syncStateToLoro({
            root: { remote: 'initial', first: 'first', second: 'initial' },
          })
        );
        await entered.promise;
        if (mode !== 'missing dependency')
          source.emit({ type: 'update', update: firstPacket });
        source.emit({ type: 'update', update: secondPacket });
        // This full snapshot still has the unseen peer fields. It must be
        // written before the packets, without borrowing their values in a builder.
        writes.push(
          owner.engine.syncStateToLoro(() => {
            if (mode === 'throw') throw new Error('builder failed');
            return {
              root: { remote: 'initial', first: 'second', second: 'initial' },
            };
          })
        );
        if (mode === 'readonly') readonly = true;
        if (mode === 'restart') {
          owner.engine.stop();
          owner.engine.start();
          writes.push(
            owner.engine.syncStateToLoro({
              root: { remote: 'initial', first: 'third', second: 'initial' },
            })
          );
        }
        if (mode === 'reset') writes.push(owner.engine.reset());
        importsBeforeRelease = [...imports];
        release.resolve();
      }
      expect(importsBeforeRelease).toEqual([]);

      const settled = await Promise.allSettled(writes);
      expect(
        settled.filter((result) => result.status === 'rejected')
      ).toHaveLength(mode === 'throw' ? 1 : 0);
      if (mode === 'write error') await restarted.promise;
      if (mode !== 'capture after import') await delivered.promise;
      await wal.flushPending();
      const expected = {
        root: { remote: 'incoming', first: expectedFirst, second: 'peer' },
      };
      expect(manager.state?.state).toEqual(expected);
      expect(view).toEqual(expected);
      expect(peer.toJSON()).toEqual(expected);
      expect((await wal.summary()).dirty).toBe(0);
      expect(reset).toHaveBeenCalledTimes(
        ['reset', 'write error'].includes(mode) ? 1 : 0
      );
      const stalePackets = ['reset', 'restart', 'write error'].includes(mode)
        ? imports.filter(
            (packet) => packet === firstPacket || packet === secondPacket
          )
        : [];
      expect(stalePackets).toEqual([]);
      const expectedReceived =
        mode === 'capture after import'
          ? [{ root: { remote: 'incoming', first: 'initial', second: 'peer' } }]
          : received;
      expect(received).toEqual(expectedReceived);
    } finally {
      release.resolve();
      owner.off();
      owner.engine.stop();
      wal.destroy();
      owner.dispose();
      manager.dispose();
      peer.free();
      seed.free();
    }
  });

  it.each([
    { label: 'local then remote', before: 1, after: 0, mode: 'normal' },
    { label: 'remote then local', before: 0, after: 1, mode: 'normal' },
    { label: 'remote then two locals', before: 0, after: 2, mode: 'normal' },
    { label: 'local, remote, local', before: 1, after: 1, mode: 'normal' },
    { label: 'revoked queued write', before: 0, after: 1, mode: 'revoked' },
    { label: 'throwing queued builder', before: 0, after: 1, mode: 'throw' },
    {
      label: 'failed write returns Err and resets',
      before: 0,
      after: 1,
      mode: 'write error',
    },
    { label: 'owner stops after commit', before: 0, after: 1, mode: 'stop' },
    { label: 'owner resets after commit', before: 0, after: 1, mode: 'reset' },
    {
      label: 'remote without a local write',
      before: 0,
      after: 0,
      mode: 'normal',
    },
  ])('delivers current state for $label', async ({ before, after, mode }) => {
    const seed = new LoroDoc();
    seed.getMap('root').set('remote', 'initial');
    seed.commit();
    const manager = new LoroManager(protocol, {
      documentId: 'delivery-test',
      ownsTelemetry: false,
    });
    expect(
      (
        await manager.initializeFromSnapshot(seed.export({ mode: 'snapshot' }))
      ).isOk()
    ).toBe(true);
    const peer = manager.doc.fork();
    peer.getMap('root').set('remote', 'incoming');
    peer.commit();
    const resetDoc = new LoroDoc();
    resetDoc.getMap('root').set('remote', 'reset');
    resetDoc.commit();
    const received: { root: Record<string, string | undefined> }[] = [];
    const writes: Promise<void>[] = [];
    const notified = Promise.withResolvers<void>();
    const delivered = Promise.withResolvers<void>();
    let seen = false;
    let readonly = false;
    let writeCount = 0;
    let reset: Promise<void> | undefined;
    const owner = createRoot((dispose) => {
      const awareness = createAwareness(manager.peerIdStr, 'viewer', {
        encode: (value: string) => value,
        decode: (value: string) => value,
      });
      const live = createNoopLiveSyncSource('delivery-test');
      if (mode === 'write error')
        live.requestSnapshot = () =>
          ResultAsync.fromSafePromise(
            Promise.resolve(resetDoc.export({ mode: 'snapshot' }))
          );
      const wal = new WALSyncer(new InMemoryWALStore<Uint8Array>(), (updates) =>
        live.pushUpdate(updates)
      );
      const engine = new SyncEngine({
        loroManager: manager,
        awareness,
        syncs: { wal, live },
        readonly: () => readonly,
        bindings: {
          onRemoteState: (state) => {
            received.push(structuredClone(state));
            delivered.resolve();
          },
        },
      });
      const save = () => {
        const field = writeCount++ ? 'second' : 'first';
        writes.push(
          engine.syncStateToLoro((stored) => {
            if (mode === 'throw') throw new Error('builder failed');
            if (mode === 'write error') manager.doc.detach();
            return { root: { ...stored?.root, [field]: 'saved' } };
          })
        );
      };
      const off = manager.onStateChange((update) => {
        if (update.metadata.direction === SyncDirection.TO_LORO) {
          if (mode === 'stop') engine.stop();
          if (mode === 'reset' && !reset)
            reset = engine.reset(() =>
              ResultAsync.fromSafePromise(
                Promise.resolve(resetDoc.export({ mode: 'snapshot' }))
              )
            );
          engine.onStateUpdate(update);
          return;
        }
        if (seen) {
          engine.onStateUpdate(update);
          return;
        }
        seen = true;
        for (let i = 0; i < before; i++) save();
        engine.onStateUpdate(update);
        for (let i = 0; i < after; i++) save();
        if (mode === 'revoked') readonly = true;
        notified.resolve();
      });
      return { engine, wal, off, dispose };
    });
    try {
      owner.engine.start();
      expect(manager.importUpdate(peer.export({ mode: 'update' })).isOk()).toBe(
        true
      );
      await notified.promise;
      const settled = await Promise.allSettled(writes);
      if (reset) await reset;
      if (mode !== 'stop') await delivered.promise;
      expect(
        settled.filter((result) => result.status === 'rejected')
      ).toHaveLength(mode === 'throw' ? 1 : 0);
      const fields: Record<string, string> = {
        remote: ['reset', 'write error'].includes(mode) ? 'reset' : 'incoming',
      };
      if (
        !['revoked', 'throw', 'reset', 'write error'].includes(mode) &&
        before + after > 0
      )
        fields.first = 'saved';
      if (before + after > 1) fields.second = 'saved';
      expect(manager.state?.state).toEqual({ root: fields });
      expect(received).toEqual(mode === 'stop' ? [] : [{ root: fields }]);
      // Ordinary local writes and ignored notifications never add deliveries.
      readonly = false;
      if (mode === 'stop') owner.engine.start();
      const previousDeliveries = received.length;
      await owner.engine.syncStateToLoro((stored) => stored ?? { root: {} });
      const state = manager.state;
      if (!state) throw new Error('Missing current state');
      owner.engine.onStateUpdate({
        ...state,
        metadata: { direction: SyncDirection.TO_LORO },
      });
      owner.engine.onStateUpdate({
        ...state,
        metadata: {
          direction: SyncDirection.FROM_LORO,
          tags: [LoroStateTag.Initialize],
        },
      });
      await Promise.resolve();
      expect(received).toHaveLength(previousDeliveries);
    } finally {
      owner.off();
      owner.engine.stop();
      owner.wal.destroy();
      owner.dispose();
      manager.dispose();
      peer.free();
      seed.free();
      resetDoc.free();
    }
  });
});
