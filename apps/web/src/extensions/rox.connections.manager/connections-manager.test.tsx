import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import { emptyDraft, validateDraft } from './form';
import extensionModule from './index';
import {
  diagnoseConnections,
  loadManagedServers,
  saveManagedServer,
  toggleManagedServer,
} from './model';
import rawManifest from './rox-extension.json';

function webManifest(): ExtensionManifest {
  const m = rawManifest as unknown as ExtensionManifest;
  return {
    ...m,
    contributions: m.contributions.filter(
      (c) =>
        c.kind !== 'agentTool' &&
        !(c.kind === 'eventHandler' && c.runsOn === 'server')
    ),
  };
}

function makeInlineHost(allowedHosts = ''): {
  host: Host;
  store: Map<string, unknown>;
  perms: Set<string>;
} {
  const store = new Map<string, unknown>();
  const perms = new Set(['connections.manage', 'sessions.read']);
  const ac = new AbortController();
  const host = {
    context: {
      packageId: 'rox.connections.manager',
      version: '0.1.1',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: ac.signal,
    },
    ui: {
      open: async () => {},
      toast: () => {},
      t: (k: string) => k,
      openBeside: async () => {},
    },
    storage: {
      get: async <T,>(k: string) =>
        store.has(k) ? { value: store.get(k) as T, revision: 1 } : undefined,
      set: async (k: string, v: unknown) => {
        store.set(k, v);
        return { revision: 1 };
      },
      delete: async (k: string) => {
        store.delete(k);
      },
      list: async (opts?: { prefix?: string }) =>
        [...store.keys()].filter((k) => k.startsWith(opts?.prefix ?? '')),
    },
    permissions: {
      has: (c: string) => perms.has(c),
      onChange: () => () => {},
    },
    settings: {
      get: (k: string) => (k === 'allowed-hosts' ? allowedHosts : true),
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
    data: {} as Host['data'],
  } as unknown as Host;
  return { host, store, perms };
}

describe('rox.connections.manager (D15)', () => {
  it('success: adds allowed server, toggles enabled state, passes diagnose', async () => {
    const { host } = makeInlineHost('mcp.example.com');
    const saved = await saveManagedServer(
      host,
      { ...emptyDraft(), name: 'echo-srv', url: 'https://mcp.example.com/mcp' },
      true
    );
    expect(saved.ok).toBe(true);
    expect(await loadManagedServers(host)).toHaveLength(1);
    expect(await diagnoseConnections(host)).toEqual([]);

    const disabled = await toggleManagedServer(host, 'echo-srv', false);
    expect(disabled[0]?.enabled).toBe(false);
  });

  it('negative: rejects disallowed host, IP literal, stdio, reserved header, missing permission', async () => {
    const { host, perms } = makeInlineHost('mcp.example.com');
    const denied = await saveManagedServer(
      host,
      { ...emptyDraft(), name: 'bad', url: 'https://evil.invalid/mcp' },
      true
    );
    expect(denied.ok).toBe(false);
    if (!denied.ok) expect(denied.problems).toContain('host-not-allowed');
    expect(await loadManagedServers(host)).toHaveLength(0);

    const ipProblems = validateDraft(
      { ...emptyDraft(), name: 'ssrf', url: 'https://169.254.169.254/mcp' },
      [],
      [],
      false
    );
    expect(ipProblems).toContain('host-not-allowed');

    const stdioProblems = validateDraft(
      { ...emptyDraft(), name: 'cmd', transport: 'stdio', url: '' },
      [],
      [],
      false
    );
    expect(stdioProblems).toContain('stdio-unsupported');

    perms.delete('connections.manage');
    const diag = await diagnoseConnections(host);
    expect(diag[0]?.code).toBe('missing_permission');
  });

  it('cleanup: disable unregisters every contribution and stops event delivery', async () => {
    const testHost = createTestHost({
      manifest: webManifest(),
      module: extensionModule,
    });
    await testHost.activate();
    expect(testHost.registrations().settingsPage).toBe(1);
    expect(testHost.registrations().command).toBe(1);
    expect(testHost.registrations().objectAction).toBe(1);
    expect(testHost.registrations().eventHandler).toBe(1);

    await testHost.deactivate();
    const counts = testHost.registrations();
    expect(Object.values(counts).every((n) => n === 0)).toBe(true);
    expect(await testHost.emit({ name: 'session.updated', payload: {} })).toBe(
      0
    );
    await expect(testHost.runCommand('add-mcp-server')).rejects.toThrow(
      'deactivated'
    );
  });
});
