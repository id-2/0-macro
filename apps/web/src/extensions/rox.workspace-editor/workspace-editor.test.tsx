import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import mod, { activeListenerCount } from './index';
import {
  applyReload,
  applyWritten,
  deleteEditorData,
  type EditorTab,
  loadEditorSession,
  MAX_OPEN_TABS,
  openTab,
  saveEditorSession,
  toPersistedSession,
  updateDraft,
} from './model';
import previousMod from './previous/index';
import previousManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';

const withServerHandlers = (m: typeof mod) => ({
  ...m,
  handlers: {
    ...m.handlers,
    toolWorkspaceFiles: async () => ({}),
    workspaceFilesAdapter: async () => ({}),
  },
});

describe('rox.workspace-editor', () => {
  it('manages up to 12 tabs, edits drafts, and applies revision-checked saves', () => {
    let tabs: EditorTab[] = [];
    for (let i = 0; i < 15; i += 1) {
      tabs = openTab(tabs, {
        path: `src/file-${i}.ts`,
        sha256: `rev-${i}`,
        savedContent: `const v = ${i};`,
        draftContent: `const v = ${i};`,
        readOnly: false,
        scrollTop: i * 10,
      });
    }
    expect(tabs).toHaveLength(MAX_OPEN_TABS);

    const edited = updateDraft(tabs, 'src/file-14.ts', 'const v = 999;');
    const saved = applyWritten(
      edited,
      'src/file-14.ts',
      'rev-14-next',
      'const v = 999;'
    );
    const current = saved.find((t) => t.path === 'src/file-14.ts')!;
    expect(current.sha256).toBe('rev-14-next');
    expect(current.savedContent).toBe('const v = 999;');
  });

  it('handles concurrent external revision conflict via reload and excludes unsaved drafts from KV', () => {
    const initial: EditorTab[] = [
      {
        path: 'src/a.ts',
        sha256: 'R1',
        savedContent: 'const rate = 1;',
        draftContent: 'const rate = 2; // unsaved draft',
        readOnly: false,
        scrollTop: 42,
      },
    ];

    // Persisted metadata never carries unsaved draft text.
    const persisted = toPersistedSession(initial, 'src/a.ts');
    expect(JSON.stringify(persisted)).not.toContain('unsaved draft');
    expect(persisted.tabs).toEqual([{ path: 'src/a.ts', scrollTop: 42 }]);

    // Reload resolves conflict with external R2 content.
    const reloaded = applyReload(initial, {
      path: 'src/a.ts',
      expectedSha256: 'R1',
      currentSha256: 'R2',
      currentContent: 'const rate = 99; // external',
    });
    expect(reloaded[0]?.sha256).toBe('R2');
    expect(reloaded[0]?.draftContent).toBe('const rate = 99; // external');
  });

  it('unregisters cleanly on disable, wipes KV on delete-data, and supports 0.1.0 rollback', async () => {
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers(mod),
      granted: ['sessions.read', 'files.read', 'files.write'],
    });
    await host.activate();
    expect(activeListenerCount()).toBe(1);
    expect(host.registrations().command).toBe(2);
    expect(host.registrations().agentTool).toBe(1);

    await host.runCommand('search-in-files');
    await host.runCommand('go-to-file');

    const kv = new Map<string, { value: unknown; revision: number }>();
    const fakeHost = {
      storage: {
        get: async (k: string) => kv.get(k),
        set: async (k: string, v: unknown) => {
          kv.set(k, { value: v, revision: 1 });
          return { revision: 1 };
        },
        delete: async (k: string) => {
          kv.delete(k);
        },
        list: async ({ prefix = '' }: { prefix?: string } = {}) =>
          [...kv.keys()].filter((k) => k.startsWith(prefix)),
      },
    } as unknown as Parameters<typeof saveEditorSession>[0];

    await saveEditorSession(
      fakeHost,
      'sess-1',
      [
        {
          path: 'src/a.ts',
          sha256: 'R1',
          savedContent: 'a',
          draftContent: 'secret draft',
          readOnly: false,
          scrollTop: 0,
        },
      ],
      'src/a.ts'
    );
    expect((await loadEditorSession(fakeHost, 'sess-1'))?.tabs).toHaveLength(1);
    await deleteEditorData(fakeHost);
    expect(await loadEditorSession(fakeHost, 'sess-1')).toBeUndefined();

    await host.deactivate();
    expect(activeListenerCount()).toBe(0);
    for (const count of Object.values(host.registrations())) {
      expect(count).toBe(0);
    }

    // Version 0.1.0 rollback activates and deactivates cleanly.
    const prevHost = createTestHost({
      manifest: previousManifest as unknown as ExtensionManifest,
      module: withServerHandlers(previousMod),
      granted: ['sessions.read', 'files.read', 'files.write'],
    });
    await prevHost.activate();
    expect(prevHost.registrations().agentTool).toBe(1);
    await prevHost.deactivate();
    expect(prevHost.registrations().agentTool).toBe(0);
  });
});
