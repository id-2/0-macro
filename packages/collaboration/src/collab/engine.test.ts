import { schema } from '@loro-mirror/core';
import { LoroDoc } from 'loro-crdt';
import { err, ok, ResultAsync } from 'neverthrow';
import { describe, expect, it, vi } from 'vitest';
import { SyncEngine } from './engine';
import { LoroManager, LoroManagerError } from './manager';
import type { RawUpdate } from './shared';
import {
  createNoopLiveSyncSource,
  type LiveSyncSource,
  SyncError,
} from './source';
import {
  MockChatter,
  MockLiveSyncSource,
  MockLoroManager,
  MockWALStore,
  makeTestWAL,
} from './testing';
import { WALSyncer } from './wal';

const emptySnapshot = () => new LoroDoc().export({ mode: 'snapshot' });

function makeAwareness() {
  return {
    local: () => undefined,
    updateLocalAwareness: vi.fn(),
    getEncodedLocalAwareness: vi.fn(() => new Uint8Array()),
    importRemoteAwareness: vi.fn(),
  } as any;
}

const versionedTextSchema = schema({
  metadata: schema.LoroMap({
    version: schema.Number(),
    remote: schema.String(),
  }),
  text: schema.LoroText(),
});

async function makeVersionedTextEngine(
  onWriteBlocked?: (blocked: boolean) => void
) {
  const seed = new LoroDoc();
  seed.getMap('metadata').set('version', 1);
  seed.getMap('metadata').set('remote', 'before');
  seed.getText('text').insert(0, 'draft');
  const snapshot = seed.export({ mode: 'snapshot' });
  seed.free();

  const source = new MockLiveSyncSource();
  const { wal } = makeTestWAL(source);
  const manager = new LoroManager(versionedTextSchema, {
    documentId: source.documentId,
  });
  expect((await manager.initializeFromSnapshot(snapshot)).isOk()).toBe(true);
  const chatter = new MockChatter();
  const onRemoteState = vi.fn();
  const engine = new SyncEngine({
    loroManager: manager,
    awareness: makeAwareness(),
    syncs: { wal, live: source },
    bindings: { onRemoteState },
    onWriteBlocked,
    makeChatter: () => chatter,
  });
  return { chatter, engine, manager, onRemoteState, snapshot, source, wal };
}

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
    const drained = engine.waitForLocalWrites();
    engine.stop();
    release.resolve();
    await write;
    expect(await drained).toBe(false);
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
    const settled = vi.fn();
    const drained = engine.waitForLocalWrites().then((ready) => {
      settled(manager.syncToLoro.mock.calls.length);
      return ready;
    });
    manager.state = {
      state: { written: 'first' },
      metadata: { direction: 'TO_LORO' },
    } as never;
    expect(build).not.toHaveBeenCalled();
    await Promise.resolve();
    expect(settled).not.toHaveBeenCalled();

    release.resolve();
    await Promise.all([first, second]);
    expect(await drained).toBe(true);
    expect(settled).toHaveBeenCalledWith(2);
    expect(manager.syncToLoro).toHaveBeenCalledTimes(2);

    expect(build).toHaveBeenCalledWith({ written: 'first' });
    expect(manager.syncToLoro).toHaveBeenLastCalledWith({
      builtOn: { written: 'first' },
    });
    wal.destroy();
  });
  it('publishes the version and text as one update before importing queued remote edits', async () => {
    const { chatter, engine, manager, snapshot, source, wal } =
      await makeVersionedTextEngine();
    const append = vi.spyOn(wal, 'append');
    const replica = new LoroDoc();
    replica.import(snapshot);
    const remote = new LoroDoc();
    remote.import(snapshot);
    const remoteFrom = remote.oplogVersion();
    remote.getMap('metadata').set('remote', 'after');
    const remoteUpdate = remote.export({ mode: 'update', from: remoteFrom });
    remote.free();

    const origins: (string | undefined)[] = [];
    const appendCountAtImport: number[] = [];
    manager.doc.subscribe((event) => {
      if (event.by === 'local') origins.push(event.origin);
      if (event.by === 'import') {
        appendCountAtImport.push(append.mock.calls.length);
      }
    });
    const entered = Promise.withResolvers<void>();
    const release = Promise.withResolvers<void>();
    const sync = manager.syncToLoro.bind(manager);
    const syncToLoro = vi
      .spyOn(manager, 'syncToLoro')
      .mockImplementationOnce(async (next, options) => {
        const result = sync(next, options);
        entered.resolve();
        await release.promise;
        return result;
      });

    engine.start();
    const write = engine.syncStateToLoro(
      { text: 'edited', metadata: { version: 2, remote: 'before' } },
      (stored, next) => ({ ...stored, metadata: next.metadata })
    );
    try {
      await entered.promise;
      expect(manager.doc.getText('text').toString()).toBe('edited');
      expect(manager.doc.getMap('metadata').get('version')).toBe(2);
      expect(append).not.toHaveBeenCalled();
      expect(chatter.posted).toEqual([]);

      source.emit({ type: 'update', update: remoteUpdate });
      release.resolve();
      await write;
      await vi.waitFor(() => {
        expect(manager.doc.getMap('metadata').get('remote')).toBe('after');
      });

      expect(syncToLoro).toHaveBeenCalledOnce();
      expect(origins).toEqual(['history-markdown-version', 'to-loro']);
      expect(appendCountAtImport).toEqual([1]);
      expect(append).toHaveBeenCalledOnce();
      const [update] = append.mock.calls[0]!;
      expect(chatter.posted).toEqual([{ type: 'update', data: update }]);
      expect(replica.import(update).pending?.size ?? 0).toBe(0);
      expect(replica.getMap('metadata').get('version')).toBe(2);
      expect(replica.getText('text').toString()).toBe('edited');
      expect(replica.getMap('metadata').get('remote')).toBe('before');

      await engine.syncStateToLoro(manager.state!.state, (stored) => stored);
      expect(append).toHaveBeenCalledOnce();
    } finally {
      release.resolve();
      await write;
      engine.stop();
      manager.dispose();
      replica.free();
      wal.destroy();
    }
  });

  it.each(['automatic recovery', 'snapshot failure', 'owner stop'] as const)(
    'blocks writes after a partial batch until safe to resume: %s',
    async (mode) => {
      const onWriteBlocked = vi.fn<(blocked: boolean) => void>();
      const { chatter, engine, manager, onRemoteState, snapshot, source, wal } =
        await makeVersionedTextEngine(onWriteBlocked);
      const append = vi.spyOn(wal, 'append');
      const entered = Promise.withResolvers<void>();
      const release = Promise.withResolvers<void>();
      const live: LiveSyncSource = source;
      vi.spyOn(live, 'requestSnapshot').mockImplementationOnce(() => {
        entered.resolve();
        const pending = ResultAsync.fromSafePromise(
          release.promise.then(() => snapshot)
        );
        return mode === 'snapshot failure'
          ? pending.andThen(() =>
              err(SyncError.invalidSnapshot('snapshot unavailable'))
            )
          : pending;
      });
      const reset = vi.spyOn(engine, 'reset');
      const mirror = manager.mirror!;
      const setState = mirror.setState.bind(mirror);
      vi.spyOn(mirror, 'setState')
        .mockImplementationOnce(setState)
        .mockImplementationOnce(() => {
          throw new Error('content write failed');
        });

      engine.start();
      try {
        const write = engine.syncStateToLoro(
          { text: 'edited', metadata: { version: 2, remote: 'before' } },
          (stored, next) => ({ ...stored, metadata: next.metadata })
        );
        const queued = engine.syncStateToLoro({
          text: 'queued',
          metadata: { version: 2, remote: 'before' },
        });
        await Promise.all([write, queued]);
        expect(reset).toHaveBeenCalledOnce();
        await entered.promise;

        expect(onWriteBlocked.mock.calls).toEqual([[true]]);
        expect(manager.doc.getMap('metadata').get('version')).toBe(2);
        expect(manager.doc.getText('text').toString()).toBe('draft');
        expect(append).not.toHaveBeenCalled();
        expect(chatter.posted).toEqual([]);
        expect(engine.isRunning).toBe(false);
        expect(engine.start()).toBe(false);

        if (mode === 'owner stop') engine.stop();
        release.resolve();
        await reset.mock.results[0]!.value;

        if (mode !== 'automatic recovery') {
          expect(onWriteBlocked.mock.calls).toEqual([[true]]);
          expect(engine.isRunning).toBe(false);
          expect(engine.start()).toBe(false);
          expect(await engine.waitForLocalWrites()).toBe(false);
          expect(manager.doc.getMap('metadata').get('version')).toBe(2);

          await engine.reset(() =>
            ResultAsync.fromSafePromise(Promise.resolve(snapshot))
          );
          expect(manager.doc.getMap('metadata').get('version')).toBe(1);
          expect(onWriteBlocked.mock.calls).toEqual([[true]]);
          expect(onRemoteState).not.toHaveBeenCalled();
          expect(engine.start()).toBe(true);
        }

        expect(engine.isRunning).toBe(true);
        expect(onRemoteState).toHaveBeenCalledOnce();
        expect(onRemoteState).toHaveBeenCalledWith({
          text: 'draft',
          metadata: { version: 1, remote: 'before' },
        });
        expect(onWriteBlocked.mock.calls).toEqual([[true], [false]]);
        expect(onRemoteState.mock.invocationCallOrder[0]).toBeLessThan(
          onWriteBlocked.mock.invocationCallOrder[1]!
        );
        await engine.syncStateToLoro({
          text: 'fresh edit',
          metadata: { version: 1, remote: 'before' },
        });
        expect(manager.doc.getText('text').toString()).toBe('fresh edit');
        expect(append).toHaveBeenCalledOnce();
      } finally {
        release.resolve();
        await reset.mock.results[0]?.value;
        engine.stop();
        manager.dispose();
        wal.destroy();
      }
    }
  );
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
