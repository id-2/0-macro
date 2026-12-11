import {
  createTestHost,
  type ExtensionManifest,
  type Host,
} from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import {
  buildSections,
  type ConversationItem,
  deleteAllGroupsData,
  executeBulkAction,
  loadGroupsState,
  pruneDeletedIds,
  reorderIds,
  saveGroupsState,
  sortConversations,
} from './groups';
import mod, { activeListenerCount } from './index';
import prevMod from './previous/index';
import prevManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';

function webOnlyManifest(raw: unknown): ExtensionManifest {
  const m = structuredClone(raw) as ExtensionManifest;
  return {
    ...m,
    contributions: m.contributions.filter(
      (c) =>
        c.kind !== 'agentTool' &&
        c.kind !== 'backgroundTask' &&
        !(c.kind === 'eventHandler' && c.runsOn === 'server')
    ),
    migrations: [],
  };
}

function makeHost(
  profileId: string,
  backing: Map<string, { value: unknown; revision: number }>,
  hasWrite = true
): Host {
  return {
    context: {
      packageId: 'rox.conversation-groups',
      version: '0.1.1',
      profileId,
      installId: 'inst-1',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t: (k) => k,
    },
    data: {} as Host['data'],
    storage: {
      get: async <T = unknown>(k: string) =>
        backing.get(k) as { value: T; revision: number } | undefined,
      set: async (k, v) => {
        const rev = (backing.get(k)?.revision ?? 0) + 1;
        backing.set(k, { value: structuredClone(v), revision: rev });
        return { revision: rev };
      },
      delete: async (k) => {
        backing.delete(k);
      },
      list: async (opts) =>
        [...backing.keys()]
          .filter((k) => k.startsWith(opts?.prefix ?? ''))
          .sort(),
    },
    permissions: {
      has: (cap) => (cap === 'sessions.write' ? hasWrite : true),
      onChange: () => () => {},
    },
    settings: {
      get: <T = unknown>() => 'manual' as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

const sampleConversations: ConversationItem[] = [
  {
    id: 'A',
    title: 'Alpha',
    status: 'active',
    kind: 'agent',
    updatedAtMs: 100,
    createdAtMs: 10,
    unread: true,
    editable: true,
  },
  {
    id: 'B',
    title: 'Beta',
    status: 'waiting',
    kind: 'agent',
    updatedAtMs: 200,
    createdAtMs: 20,
    waitingSinceMs: 50,
    unread: false,
    editable: false,
  },
  {
    id: 'C',
    title: 'Gamma',
    status: 'archived',
    kind: 'channel',
    updatedAtMs: 300,
    createdAtMs: 30,
    unread: false,
    editable: true,
  },
];

describe('B08 rox.conversation-groups', () => {
  it('acceptance §9: drags C above A, persists order across restart, isolates per profile, and collapses custom sections', async () => {
    const backing = new Map<string, { value: unknown; revision: number }>();
    const hostP1 = makeHost('profile-1', backing);
    const nextOrder = reorderIds([], ['A', 'B', 'C'], 'C', 'A');
    expect(nextOrder).toEqual(['C', 'A', 'B']);

    await saveGroupsState(hostP1, {
      manualOrder: nextOrder,
      customGroups: [{ id: 'g1', title: 'Focus', memberIds: ['C', 'A'] }],
      collapsedIds: ['custom:g1'],
    });

    // Simulate app restart with new Host instance on same profile storage
    const restartedP1 = makeHost('profile-1', backing);
    const reloaded = await loadGroupsState(restartedP1);
    const sorted = sortConversations(
      sampleConversations,
      'manual',
      reloaded.manualOrder
    );
    expect(sorted.map((c) => c.id)).toEqual(['C', 'A', 'B']);

    const sections = buildSections(
      sampleConversations,
      'manual',
      'custom',
      reloaded
    );
    expect(sections[0]?.id).toBe('custom:g1');
    expect(sections[0]?.collapsed).toBe(true);
    expect(sections[0]?.items.map((c) => c.id)).toEqual(['C', 'A']);

    // Second profile stays isolated
    const hostP2 = makeHost('profile-2', backing);
    const p2State = await loadGroupsState(hostP2);
    expect(p2State.manualOrder).toEqual([]);
  });

  it('negative: heterogeneous bulk archive respects per-item permissions and reports 1 done, 1 refused, 1 unchanged', async () => {
    const backing = new Map<string, { value: unknown; revision: number }>();
    const host = makeHost('profile-1', backing, true);
    const report = await executeBulkAction(
      host,
      sampleConversations,
      'archive'
    );
    expect(report.done).toEqual(['A']);
    expect(report.refused).toEqual([{ id: 'B', reason: 'no_permission' }]);
    expect(report.unchanged).toEqual(['C']);

    // Revoked sessions.write refuses all items without touching any
    const noWriteHost = makeHost('profile-1', backing, false);
    const allRefused = await executeBulkAction(
      noWriteHost,
      sampleConversations,
      'archive'
    );
    expect(allRefused.done).toEqual([]);
    expect(allRefused.refused).toHaveLength(3);
  });

  it('cleanup & diagnose: disable leaves 0 registrations/listeners, pruned deleted id leaves no orphan rows, deleteData clears, 0.1.0 rollback works', async () => {
    const th = createTestHost({
      manifest: webOnlyManifest(manifest),
      module: mod,
    });
    await th.activate();
    expect(th.registrations().panel).toBe(1);
    expect(activeListenerCount()).toBe(1);

    await th.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    // Prune deleted conversation A across disable/re-enable
    const backing = new Map<string, { value: unknown; revision: number }>();
    const host = makeHost('profile-1', backing, false);
    await saveGroupsState(host, {
      manualOrder: ['C', 'A', 'B'],
      customGroups: [{ id: 'g1', title: 'Focus', memberIds: ['A', 'B'] }],
      collapsedIds: [],
    });
    const pruned = pruneDeletedIds(
      await loadGroupsState(host),
      new Set(['B', 'C'])
    );
    expect(pruned.manualOrder).toEqual(['C', 'B']);
    expect(pruned.customGroups[0]?.memberIds).toEqual(['B']);

    // Diagnose detects missing sessions.write
    expect(await mod.diagnose!(host)).toEqual([
      { code: 'permission_revoked', messageKey: 'diag_missing_sessions_write' },
    ]);

    // deleteData clears all profile states
    expect(await deleteAllGroupsData(host)).toBe(1);
    expect((await loadGroupsState(host)).manualOrder).toEqual([]);

    // Previous version 0.1.0 activates and deactivates cleanly
    const thPrev = createTestHost({
      manifest: webOnlyManifest(prevManifest),
      module: prevMod,
    });
    await thPrev.activate();
    expect(thPrev.registrations().panel).toBe(1);
    await thPrev.deactivate();
    expect(Object.values(thPrev.registrations()).every((n) => n === 0)).toBe(
      true
    );
  });
});
