import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost, fixtureRef } from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import mod, { activeListenerCount } from './index';
import {
  clearPackageData,
  formatBytes,
  loadLastFolder,
  normalizeRelativePath,
  saveLastFolder,
} from './model';
import previousMod from './previous/index';
import previousManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';

const withServerHandlers = (m: typeof mod) => ({
  ...m,
  handlers: {
    ...m.handlers,
    filesAdapter: async () => ({}),
    runUploadGc: async () => {},
  },
});

describe('rox.machine-files', () => {
  it('passes a file to the agent, renames inside grant, and formats sizes', async () => {
    const submitted: unknown[] = [];
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers(mod),
      granted: ['sessions.read', 'sessions.write', 'files.read', 'files.write'],
      data: {
        'sessions.submit': (req: unknown) => {
          submitted.push(req);
        },
      },
    });

    await host.activate();
    expect(host.registrations().panel).toBe(2);
    expect(host.registrations().objectAction).toBe(3);
    expect(host.registrations().executorAdapter).toBe(1);

    const file = fixtureRef('file', 'b.txt');
    await host.runObjectAction('rename-file', [file]);
    await host.runObjectAction('send-to-agent', [file]);
    await host.runCommand('open-machine-files');

    expect(submitted).toHaveLength(1);
    expect(formatBytes(1536)).toBe('1.5 KB');
    expect(normalizeRelativePath('docs/report.txt')).toBe('docs/report.txt');
    await host.deactivate();
  });

  it('refuses escaping paths and reports revoked permissions in diagnose', async () => {
    expect(normalizeRelativePath('../outside/secret.txt')).toBeNull();
    expect(normalizeRelativePath('/etc/passwd')).toBeNull();

    const submitted: unknown[] = [];
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers(mod),
      granted: ['sessions.read'],
      data: {
        'sessions.submit': (req: unknown) => {
          submitted.push(req);
        },
      },
    });
    await host.activate();
    const file = fixtureRef('file', 'secret.txt');
    await host.runObjectAction('send-to-agent', [file]);
    expect(submitted).toHaveLength(0);

    const fakeHost = {
      permissions: { has: () => false, onChange: () => () => {} },
    } as unknown as Parameters<NonNullable<typeof mod.diagnose>>[0];
    const problems = await mod.diagnose!(fakeHost);
    expect(problems.length).toBeGreaterThanOrEqual(2);
    expect(problems[0]?.code).toBe('permission_revoked');
    await host.deactivate();
  });

  it('unregisters cleanly on disable, clears data on delete-data, and supports 0.1.0 rollback', async () => {
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers(mod),
      granted: ['sessions.read', 'sessions.write', 'files.read', 'files.write'],
    });
    await host.activate();
    expect(activeListenerCount()).toBe(1);

    const storageMock = new Map<string, { value: unknown; revision: number }>();
    const fakeHost = {
      storage: {
        get: async (k: string) => storageMock.get(k),
        set: async (k: string, v: unknown) => {
          storageMock.set(k, { value: v, revision: 1 });
          return { revision: 1 };
        },
        delete: async (k: string) => {
          storageMock.delete(k);
        },
        list: async ({ prefix = '' }: { prefix?: string } = {}) =>
          [...storageMock.keys()].filter((k) => k.startsWith(prefix)),
      },
      ui: { toast: () => {} },
    } as unknown as Parameters<typeof saveLastFolder>[0];

    await saveLastFolder(fakeHost, 'grant-1', 'sub/dir');
    expect(await loadLastFolder(fakeHost, 'grant-1')).toBe('sub/dir');
    await clearPackageData(fakeHost);
    expect(await loadLastFolder(fakeHost, 'grant-1')).toBe('');

    await host.deactivate();
    expect(activeListenerCount()).toBe(0);
    for (const count of Object.values(host.registrations())) {
      expect(count).toBe(0);
    }

    // Version 0.1.0 rollback activates and deactivates cleanly.
    const prevHost = createTestHost({
      manifest: previousManifest as unknown as ExtensionManifest,
      module: withServerHandlers(previousMod),
      granted: ['sessions.read', 'sessions.write', 'files.read', 'files.write'],
    });
    await prevHost.activate();
    expect(prevHost.registrations().panel).toBe(2);
    await prevHost.deactivate();
    expect(prevHost.registrations().panel).toBe(0);
  });
});
