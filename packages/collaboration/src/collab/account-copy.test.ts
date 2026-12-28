import 'fake-indexeddb/auto';
import { schema } from '@loro-mirror/core';
import { LoroDoc } from 'loro-crdt';
import { describe, expect, it, vi } from 'vitest';
import {
  findUnownedEdits,
  openAccountCopy,
  takeUnownedEdits,
} from './account-copy';
import type { ChatterMessage } from './chatter';
import { createLoroManager } from './manager';
import type { RawUpdate } from './shared';
import {
  IDBSnapshotStore,
  LORO_SNAPSHOT_DB_NAME,
  loadCachedState,
} from './snapshot-store';
import { TestServer } from './test-utils/test-server';
import { BrowserWALStore, LORO_WAL_DB_NAME, WALSyncer } from './wal';

const docSchema = schema({ values: schema.LoroMap({}) });

type Stores = Pick<ReturnType<typeof openAccountCopy>, 'snapshots' | 'wal'>;

function sharedDocument() {
  const server = new TestServer();
  server.doc.getMap('values').set('shared', 'from the team');
  server.doc.commit();
  return server;
}

/** Edits the document offline and closes it with the edit unsent. */
async function editOffline(server: TestServer, stores: Stores, key: string) {
  const doc = new LoroDoc();
  doc.import(server.shallowSnapshot());
  const before = doc.version();
  doc.getMap('values').set(key, 'written offline');
  doc.commit();
  const offline = new WALSyncer<RawUpdate>(stores.wal, async () => false);
  await offline.append(doc.export({ mode: 'update', from: before }));
  await stores.snapshots.save(
    doc.export({ mode: 'shallow-snapshot', frontiers: doc.oplogFrontiers() })
  );
}

/** Opens the document online: sends what is unsent, returns what shows. */
async function openOnline(server: TestServer, documentId: string, who: string) {
  const { snapshots, wal } = openAccountCopy(documentId, who);
  const manager = createLoroManager(docSchema, { documentId });
  await loadCachedState(manager, snapshots, wal);
  const sent: RawUpdate[] = [];
  const online = new WALSyncer<RawUpdate>(wal, async (updates) => {
    for (const update of updates) server.applyUpdate(update);
    sent.push(...updates);
    return true;
  });
  await online.flushPending();
  return { shown: manager.doc.getMap('values').toJSON(), sent };
}

/** The stores as they were before copies had an owner. */
function unownedStores(documentId: string): Stores {
  return {
    snapshots: new IDBSnapshotStore(LORO_SNAPSHOT_DB_NAME, documentId),
    wal: new BrowserWALStore(LORO_WAL_DB_NAME, documentId),
  };
}

describe('two accounts in one browser', () => {
  it("never sends or shows one account's unsent edit under the other", async () => {
    const server = sharedDocument();
    await editOffline(server, openAccountCopy('two', 'first'), 'mine');

    const second = await openOnline(server, 'two', 'second');
    expect(second.sent).toEqual([]);
    expect(second.shown).not.toHaveProperty('mine');
    expect(server.doc.getMap('values').get('mine')).toBeUndefined();

    const first = await openOnline(server, 'two', 'first');
    expect(first.shown).toHaveProperty('mine', 'written offline');
    expect(server.doc.getMap('values').get('mine')).toBe('written offline');
  });

  it("keeps open tabs of the two accounts out of each other's channel", async () => {
    const heard: string[] = [];
    const listen = (who: string) => {
      const chatter = openAccountCopy('tabs', who).makeChatter();
      chatter.subscribe(() => heard.push(who));
      return chatter;
    };
    const tabs = ['first', 'second'].map(listen);
    const writer = openAccountCopy('tabs', 'first').makeChatter();
    try {
      writer.post({ type: 'update', data: new Uint8Array([1]) });
      await vi.waitFor(() => expect(heard).toContain('first'));
      expect(heard).toEqual(['first']);
    } finally {
      for (const chatter of [...tabs, writer]) chatter.close();
    }
  });
});

describe('unsent edits without an owner', () => {
  it('are neither sent, shown nor deleted when an account opens the document', async () => {
    const server = sharedDocument();
    await editOffline(server, unownedStores('old'), 'unowned');

    const opened = await openOnline(server, 'old', 'someone');
    expect(opened.sent).toEqual([]);
    expect(opened.shown).not.toHaveProperty('unowned');
    expect(await findUnownedEdits('old')).toHaveLength(1);
  });

  it('include those of an earlier page that did not know who was signed in', async () => {
    const server = sharedDocument();
    const earlierPage = JSON.stringify([null, 'unknown', 'earlier page']);
    await editOffline(server, unownedStores(earlierPage), 'unowned');
    await editOffline(server, openAccountCopy('unknown', undefined), 'current');
    expect(await findUnownedEdits('unknown')).toHaveLength(1);
    expect(await takeUnownedEdits('unknown', 'owner')).toBe(1);
    await openOnline(server, 'unknown', 'owner');
    expect(server.doc.getMap('values').get('unowned')).toBe('written offline');
  });

  it('become the account’s once taken: open tabs get them and they are sent', async () => {
    const server = sharedDocument();
    await editOffline(server, unownedStores('taken'), 'unowned');
    const received: ChatterMessage[] = [];
    const tab = openAccountCopy('taken', 'owner').makeChatter();
    tab.subscribe((message) => received.push(message));

    try {
      expect(await takeUnownedEdits('taken', 'owner')).toBe(1);
      await vi.waitFor(() => expect(received).toHaveLength(1));
    } finally {
      tab.close();
    }
    expect(received[0]?.type).toBe('update');
    expect(await findUnownedEdits('taken')).toEqual([]);
    expect(await takeUnownedEdits('taken', 'owner')).toBe(0);

    expect((await openOnline(server, 'taken', 'other')).sent).toEqual([]);
    await openOnline(server, 'taken', 'owner');
    expect(server.doc.getMap('values').get('unowned')).toBe('written offline');
  });
});
