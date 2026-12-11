// Web tests for `rox.project-memory` (B05): acceptance, isolation, deletion/cleanup, rollback.

import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import moduleCurrent from './index';
import {
  deleteAllProjectMemoryData,
  forgetProjectMemory,
  loadProjectMemories,
  type ProjectMemoryRecord,
} from './model';
import modulePrev from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { MemoryPanel } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const prevManifest = rawPrevManifest as unknown as ExtensionManifest;
const toWebManifest = (m: ExtensionManifest): ExtensionManifest => ({
  ...m,
  contributions: m.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
});

function makeHost(
  records: ProjectMemoryRecord[],
  perms = ['sessions.read']
): Host {
  const store = new Map<string, { value: unknown; revision: number }>();
  for (const r of records) {
    store.set(`memory/${r.projectId}/${r.id}`, { value: r, revision: 1 });
  }
  return {
    context: {
      packageId: 'rox.project-memory',
      version: '0.1.1',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t: (k, v) => `${k}${v ? ` ${Object.values(v).join('/')}` : ''}`,
    },
    data: {} as Host['data'],
    storage: {
      get: async <T,>(k: string) =>
        store.get(k) as { value: T; revision: number } | undefined,
      set: async (k, v) => {
        const rev = (store.get(k)?.revision ?? 0) + 1;
        store.set(k, { value: v, revision: rev });
        return { revision: rev };
      },
      delete: async (k) => {
        store.delete(k);
      },
      list: async (opts) =>
        [...store.keys()]
          .filter((k) => k.startsWith(opts?.prefix ?? ''))
          .sort(),
    },
    permissions: { has: (c) => perms.includes(c), onChange: () => () => {} },
    settings: {
      get: <T,>() => true as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.project-memory web (B05)', () => {
  const recP1: ProjectMemoryRecord = {
    id: 'mem-1',
    projectId: 'P1',
    name: 'deploy-freeze',
    summary: 'Freeze deploys on Fridays',
    kind: 'procedure',
    pinned: true,
    importance: 90,
    version: 1,
    source: {
      kind: 'message',
      reference: 'msg-M',
      authorAgent: 'agent-a',
      provider: 'provider-x',
    },
    deletedAt: null,
  };

  it('success: renders P1 records with source provenance', async () => {
    const host = makeHost([recP1]);
    const panel = render(() =>
      MemoryPanel({ host, target: { type: 'project', id: 'P1', title: 'P1' } })
    );
    expect(
      await panel.findByText('deploy-freeze', { exact: false })
    ).toBeTruthy();
    expect(panel.container.textContent).toContain('msg-M');
    panel.unmount();
  });

  it('negative: neighboring project P2 cannot see P1 records and diagnose flags revoked permission', async () => {
    const host = makeHost([recP1], []);
    expect(await loadProjectMemories(host, 'P2')).toEqual([]);
    const diags = await moduleCurrent.diagnose!(host);
    expect(diags.map((d) => d.code)).toContain('permission_revoked');
  });

  it('cleanup: deletion excludes future retrieval, disable leaves 0 registrations, delete-data purges all', async () => {
    const host = makeHost([recP1]);
    expect(await forgetProjectMemory(host, 'P1', 'mem-1')).toBe(true);
    expect(await loadProjectMemories(host, 'P1')).toEqual([]);
    expect(await deleteAllProjectMemoryData(host)).toBe(1);

    const testHost = createTestHost({
      manifest: toWebManifest(manifest),
      module: moduleCurrent,
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      panel: 1,
      objectAction: 1,
      settingsPage: 1,
    });
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );

    const prevHost = createTestHost({
      manifest: toWebManifest(prevManifest),
      module: modulePrev,
    });
    await prevHost.activate();
    expect(prevManifest.version).toBe('0.1.0');
    await prevHost.deactivate();
  });
});
