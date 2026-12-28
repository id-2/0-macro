import 'fake-indexeddb/auto';
import { schema } from '@loro-mirror/core';
import { LoroDoc } from 'loro-crdt';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createLoroManager } from './manager';
import type { RawUpdate } from './shared';
import {
  IDBSnapshotStore,
  LORO_SNAPSHOT_DB_NAME,
  loadCachedState,
} from './snapshot-store';
import { TestServer } from './test-utils/test-server';
import { BrowserWALStore, LORO_WAL_DB_NAME, WALSyncer } from './wal';

const DAY_MS = 24 * 60 * 60 * 1000;
const docSchema = schema({ values: schema.LoroMap({}) });

afterEach(() => {
  vi.useRealTimers();
});

/**
 * One device edits a shared document offline and closes with the edit in its
 * log and its snapshot. The team keeps editing, and the device reopens the
 * document online `days` later.
 */
async function reopenAfter(days: number) {
  vi.useFakeTimers({ toFake: ['Date'] });
  const documentId = `offline-${days}-days`;
  const wal = () =>
    new BrowserWALStore<RawUpdate>(LORO_WAL_DB_NAME, documentId);
  const snapshots = new IDBSnapshotStore<RawUpdate>(
    LORO_SNAPSHOT_DB_NAME,
    documentId
  );
  const server = new TestServer();
  const team = server.doc.getMap('values');
  team.set('shared', 'from the team');
  server.doc.commit();

  const device = new LoroDoc();
  device.import(server.shallowSnapshot());
  const offline = new WALSyncer<RawUpdate>(wal(), async () => false);
  const stored: Promise<void>[] = [];
  device.subscribeLocalUpdates((update) => {
    stored.push(offline.append(update));
  });
  device.getMap('values').set('mine', 'written offline');
  device.commit();
  await vi.waitFor(() => expect(stored).toHaveLength(1));
  await Promise.all(stored);
  await snapshots.save(
    device.export({
      mode: 'shallow-snapshot',
      frontiers: device.oplogFrontiers(),
    })
  );

  team.set('later', 'from the team');
  server.doc.commit();
  vi.setSystemTime(Date.now() + days * DAY_MS);

  const online = new WALSyncer<RawUpdate>(wal(), async (updates) => {
    for (const update of updates) server.applyUpdate(update);
    return true;
  });
  await online.flushPending();
  const manager = createLoroManager(docSchema, { documentId });
  expect(await loadCachedState(manager, snapshots, wal())).toBe(true);
  return { server, doc: manager.doc };
}

describe('edits left unsent on a device', () => {
  it.each([
    6, 8, 400,
  ])('reach the server when the document reopens %i days later, and so do the edits after them', async (days) => {
    const { server, doc } = await reopenAfter(days);
    expect(server.doc.getMap('values').toJSON()).toEqual({
      shared: 'from the team',
      mine: 'written offline',
      later: 'from the team',
    });
    expect(doc.getMap('values').get('mine')).toBe('written offline');

    const before = doc.version();
    doc.getMap('values').set('next', 'typed online');
    doc.commit();
    const status = server.doc.import(
      doc.export({ mode: 'update', from: before })
    );
    expect(status.pending).toBeFalsy();
    expect(server.doc.getMap('values').get('next')).toBe('typed online');
  });
});
