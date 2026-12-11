// Web tests for `rox.session-environment` (D04): acceptance success, negative, cleanup.
import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost, fixtureRef } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module, { activeListenerCount } from './index';
import { deleteSessionEnvData, type EnvironmentSelection } from './model';
import previousModule from './previous/index';
import previousRawManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { EnvironmentPanel } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const webManifest: ExtensionManifest = {
  ...manifest,
  contributions: manifest.contributions.filter(
    (c) =>
      c.kind !== 'executorAdapter' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
};

function makeFakeHost(
  sel?: EnvironmentSelection
): Host & { store: Map<string, EnvironmentSelection> } {
  const store = new Map<string, EnvironmentSelection>();
  if (sel) store.set(`env/${sel.sessionId}`, sel);
  return {
    store,
    context: {
      packageId: 'rox.session-environment',
      version: '0.1.1',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t: (k, vals) => (vals ? `${k}:${Object.values(vals).join(',')}` : k),
    },
    data: {} as Host['data'],
    storage: {
      get: async <T,>(k: string) =>
        store.has(k)
          ? { value: store.get(k) as unknown as T, revision: 1 }
          : undefined,
      set: async (k, v) => {
        store.set(k, v as EnvironmentSelection);
        return { revision: 2 };
      },
      delete: async (k) => {
        store.delete(k);
      },
      list: async ({ prefix = '' } = {}) =>
        [...store.keys()].filter((k) => k.startsWith(prefix)),
    },
    permissions: { has: () => true, onChange: () => () => {} },
    settings: {
      get: () => 'rox-test' as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.session-environment web', () => {
  it('success: renders selected SSH host alias and remote working directory', async () => {
    const sel: EnvironmentSelection = {
      sessionId: 'sess-1',
      hostAlias: 'rox-test',
      remoteCwd: '/srv/work',
      hostKeyFingerprint: 'SHA256:test',
      leaseId: 'lease-1',
      status: 'connected',
      selectedAtSecs: 100,
    };
    const host = makeFakeHost(sel);
    const view = render(() =>
      EnvironmentPanel({
        host,
        target: { type: 'agent-session', id: 'sess-1', title: 'S1' },
      })
    );
    expect(await view.findByTestId('env-host')).toBeTruthy();
    expect(view.getByTestId('env-host').textContent).toBe('ui_host:rox-test');
    expect(view.getByTestId('env-cwd').textContent).toBe('ui_cwd:/srv/work');
    expect(view.getByTestId('env-status').textContent).toBe(
      'ui_status_connected'
    );
    view.unmount();
  });

  it('negative: disconnected SSH shows unreachable banner confirming no local fallback and keeps host pinned', async () => {
    const sel: EnvironmentSelection = {
      sessionId: 'sess-1',
      hostAlias: 'rox-test',
      remoteCwd: '/srv/work',
      hostKeyFingerprint: 'SHA256:test',
      leaseId: 'lease-1',
      status: 'disconnected',
      selectedAtSecs: 100,
    };
    const host = makeFakeHost(sel);
    const view = render(() =>
      EnvironmentPanel({
        host,
        target: { type: 'agent-session', id: 'sess-1', title: 'S1' },
      })
    );
    expect(await view.findByTestId('env-disconnect-banner')).toBeTruthy();
    expect(view.getByTestId('env-disconnect-banner').textContent).toBe(
      'error_unreachable:rox-test'
    );
    expect(view.getByTestId('env-host').textContent).toBe('ui_host:rox-test');
    view.unmount();

    const noHosts: Host = {
      ...host,
      settings: {
        get: () => '' as never,
        set: async () => {},
        onChange: () => () => {},
      },
    };
    const diag = await module.diagnose?.(noHosts);
    expect(diag?.some((d) => d.code === 'no_allowed_hosts')).toBe(true);
  });

  it('cleanup: disable revokes selections and leaves 0 registrations; delete-data clears store; 0.1.0 rollback loads', async () => {
    const th = createTestHost({
      manifest: webManifest,
      module,
      granted: [
        'sessions.read',
        'sessions.write',
        'process.launch',
        'network.connect',
      ],
    });
    await th.activate();
    expect(th.registrations().panel).toBe(1);
    expect(th.registrations().objectAction).toBe(1);
    expect(activeListenerCount()).toBe(1);

    await th.runObjectAction('choose-environment', [
      fixtureRef('agent-session'),
    ]);
    await th.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    const fake = makeFakeHost({
      sessionId: 's1',
      hostAlias: 'rox-test',
      remoteCwd: '/srv/work',
      hostKeyFingerprint: 'SHA256:test',
      leaseId: 'l1',
      status: 'revoked',
      selectedAtSecs: 1,
    });
    expect(await deleteSessionEnvData(fake)).toBe(1);
    expect(fake.store.size).toBe(0);
    expect((previousRawManifest as { version: string }).version).toBe('0.1.0');
    expect(previousModule.handlers).toBeDefined();
  });
});
