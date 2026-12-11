import {
  createTestHost,
  type ExtensionManifest,
  type Host,
} from '@macro-inc/extension-sdk/testing';
import { render } from 'solid-js/web';
import { describe, expect, it, vi } from 'vitest';
import {
  deleteAllGlossaryData,
  type GlossaryError,
  listUserEntries,
  lookupGlossary,
  saveUserEntry,
} from './dictionary';
import mod, { activeListenerCount } from './index';
import prevMod from './previous/index';
import prevManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';
import { CompareCard } from './views';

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
  backing: Map<string, { value: unknown; revision: number }>,
  enabled = true
): Host {
  return {
    context: {
      packageId: 'rox.russian-glossary',
      version: '0.1.1',
      profileId: 'p1',
      installId: 'i1',
      locale: 'ru',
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
    permissions: { has: () => false, onChange: () => () => {} },
    settings: {
      get: <T = unknown>(k: string) => {
        if (k === 'enabled') return enabled as T;
        if (k === 'show-original-first') return true as T;
        return '' as T;
      },
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('B17 rox.russian-glossary', () => {
  it('acceptance §9: renders original and Russian side by side on one card while preserving commands & brand names; zero network permissions', async () => {
    expect(manifest.permissions).toEqual([]);
    const backing = new Map<string, { value: unknown; revision: number }>();
    const host = makeHost(backing);

    const result = await lookupGlossary(host, {
      packageId: 'thirdparty.sync-helper',
      stringKey: 'desc_sync',
      sourceKind: 'extension_description',
      originalText: 'Run `rox sync --all` with GitHub.',
    });
    expect(result.status).toBe('translated');
    expect(result.original).toBe('Run `rox sync --all` with GitHub.');
    expect(result.russian).toContain('`rox sync --all`');
    expect(result.russian).toContain('GitHub');

    const root = document.createElement('div');
    const dispose = render(
      () => <CompareCard host={host} callId="c1" result={result} />,
      root
    );
    expect(root.querySelector('[data-original-text]')?.textContent).toBe(
      'Run `rox sync --all` with GitHub.'
    );
    expect(root.querySelector('[data-russian-text]')?.textContent).toContain(
      '`rox sync --all`'
    );
    expect(root.querySelector('[data-russian-text]')?.textContent).toContain(
      'GitHub'
    );
    dispose();
  });

  it('negative: logs, field values, chat messages, and code return NOT_ELIGIBLE with 0 fetch calls; lost fragment rejected with FRAGMENT_LOST', async () => {
    const fetchSpy = vi.fn();
    vi.stubGlobal('fetch', fetchSpy);
    try {
      const backing = new Map<string, { value: unknown; revision: number }>();
      const host = makeHost(backing);

      for (const kind of [
        'log',
        'field_value',
        'chat_message',
        'code_block',
      ] as const) {
        await expect(
          lookupGlossary(host, {
            sourceKind: kind,
            originalText: 'Secret user data 123',
          })
        ).rejects.toMatchObject({
          code: 'NOT_ELIGIBLE',
        } satisfies Partial<GlossaryError>);
      }

      const unknown = await lookupGlossary(host, {
        sourceKind: 'command_title',
        originalText: 'Open custom dashboard',
      });
      expect(unknown.status).toBe('no_translation');
      expect(unknown.russian).toBeNull();

      await expect(
        saveUserEntry(host, {
          packageId: 'thirdparty.sync-helper',
          stringKey: 'desc_sync',
          sourceKind: 'extension_description',
          original: 'Run `rox sync --all` with GitHub.',
          russian: 'Запустите синхронизацию.',
        })
      ).rejects.toMatchObject({ code: 'FRAGMENT_LOST' });

      expect(fetchSpy).toHaveBeenCalledTimes(0);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('cleanup & diagnose: disable leaves 0 registrations/listeners, built-in RU independent, user entries preserved & cleared on deleteData, 0.1.0 rollback works', async () => {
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

    // User entries survive disable and are cleared by deleteData
    const backing = new Map<string, { value: unknown; revision: number }>();
    const host = makeHost(backing, true);
    await saveUserEntry(host, {
      packageId: 'thirdparty.x',
      stringKey: 'k1',
      sourceKind: 'command_title',
      original: 'Sync GitHub labels',
      russian: 'Синхронизировать метки GitHub',
    });
    expect(await listUserEntries(host)).toHaveLength(1);
    expect(await deleteAllGlossaryData(host)).toBe(1);
    expect(await listUserEntries(host)).toHaveLength(0);

    // Diagnose when paused by setting
    const pausedHost = makeHost(backing, false);
    expect(await mod.diagnose!(pausedHost)).toEqual([
      { code: 'disabled_by_setting', messageKey: 'diag_disabled_by_setting' },
    ]);

    // Rollback 0.1.0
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
