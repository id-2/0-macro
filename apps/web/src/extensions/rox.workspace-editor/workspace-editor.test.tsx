import type { ExtensionManifest } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import mod, { activeListenerCount } from './index';
import {
  applyReload,
  applyWritten,
  closeTab,
  deleteEditorData,
  type EditorTab,
  filterWorkspacePaths,
  loadEditorSession,
  MAX_OPEN_TABS,
  openTab,
  saveEditorSession,
  saveWorkspaceFileWithRevision,
  searchWorkspaceFiles,
  shouldShowPath,
  toPersistedSession,
  updateDraft,
  workspaceFileKey,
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

  it('supports regex search, Go-to-File filtering, path exclusions, and storage revision conflicts', async () => {
    expect(shouldShowPath('.git/config', ['.git', 'node_modules'], true)).toBe(
      false
    );
    expect(shouldShowPath('.env', ['.git'], false)).toBe(false);
    expect(shouldShowPath('src/app.ts', ['.git'], false)).toBe(true);

    const filtered = filterWorkspacePaths(
      [
        {
          name: 'src',
          kind: 'directory',
          size: 0,
          modifiedAtMs: 0,
          revision: '0-0',
        },
        {
          name: 'src/app.ts',
          kind: 'file',
          size: 20,
          modifiedAtMs: 0,
          revision: '1-20',
        },
        {
          name: 'README.md',
          kind: 'file',
          size: 10,
          modifiedAtMs: 0,
          revision: '1-10',
        },
      ],
      'app'
    );
    expect(filtered.map((entry) => entry.name)).toEqual(['src/app.ts']);

    const searchFiles = [
      {
        path: 'src/app.ts',
        content: 'const rate = 1;\nexport const count = 42;\n',
        sha256: 'r1',
        revision: '1-39',
        readOnly: false,
        size: 39,
        modifiedAtMs: 1,
      },
    ];
    expect(
      searchWorkspaceFiles(searchFiles, 'count\\s*=\\s*\\d+', true).hits
    ).toHaveLength(1);
    expect(searchWorkspaceFiles(searchFiles, '[unclosed', true).errorKey).toBe(
      'error_invalid_regex'
    );

    const closed = closeTab(
      [
        {
          path: 'src/a.ts',
          sha256: 'r1',
          savedContent: 'a',
          draftContent: 'a',
          readOnly: false,
          scrollTop: 0,
        },
        {
          path: 'src/b.ts',
          sha256: 'r2',
          savedContent: 'b',
          draftContent: 'b',
          readOnly: false,
          scrollTop: 0,
        },
      ],
      'src/b.ts',
      'src/b.ts'
    );
    expect(closed.activePath).toBe('src/a.ts');

    const kv = new Map<string, { value: unknown; revision: number }>();
    const fakeHost = {
      storage: {
        get: async (k: string) => kv.get(k),
        set: async (k: string, v: unknown) => {
          const rev = (kv.get(k)?.revision ?? 0) + 1;
          kv.set(k, { value: v, revision: rev });
          return { revision: rev };
        },
        delete: async (k: string) => {
          kv.delete(k);
        },
        list: async ({ prefix = '' }: { prefix?: string } = {}) =>
          [...kv.keys()].filter((k) => k.startsWith(prefix)),
      },
    } as unknown as Parameters<typeof saveWorkspaceFileWithRevision>[0];

    const key = workspaceFileKey('sess-1', 'src/a.ts');
    kv.set(key, {
      value: {
        path: 'src/a.ts',
        content: 'const x = 99;',
        sha256: 'R2',
        revision: '2-13',
        readOnly: false,
        size: 13,
        modifiedAtMs: 2,
      },
      revision: 2,
    });
    const staleTab: EditorTab = {
      path: 'src/a.ts',
      sha256: 'R1',
      savedContent: 'const x = 1;',
      draftContent: 'const x = 2;',
      readOnly: false,
      scrollTop: 0,
    };
    const conflictRes = await saveWorkspaceFileWithRevision(
      fakeHost,
      'sess-1',
      staleTab,
      staleTab.draftContent,
      false
    );
    expect(conflictRes).toEqual({
      status: 'conflict',
      currentSha256: 'R2',
      currentContent: 'const x = 99;',
    });
    const overwriteRes = await saveWorkspaceFileWithRevision(
      fakeHost,
      'sess-1',
      staleTab,
      staleTab.draftContent,
      true
    );
    expect(overwriteRes.status).toBe('written');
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
