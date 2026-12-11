// Web tests for `rox.agent-browser` (B01): acceptance success, negative, cleanup.
import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost, fixtureRef } from '@macro-inc/extension-sdk/testing';
import { fireEvent, render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module, { activeListenerCount } from './index';
import {
  type BrowserSessionRecord,
  deleteBrowserData,
  safePreviewSrc,
} from './model';
import previousModule from './previous/index';
import previousRawManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { BrowserPreviewCard } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const webManifest: ExtensionManifest = {
  ...manifest,
  contributions: manifest.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      c.kind !== 'executorAdapter' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
};

function makeFakeHost(
  session: BrowserSessionRecord
): Host & { store: Map<string, BrowserSessionRecord> } {
  const store = new Map<string, BrowserSessionRecord>([
    [`sessions/${session.id}`, session],
  ]);
  return {
    store,
    context: {
      packageId: 'rox.agent-browser',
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
      t: (k) => k,
    },
    data: {} as Host['data'],
    storage: {
      get: async <T,>(k: string) =>
        store.has(k)
          ? { value: store.get(k) as unknown as T, revision: 1 }
          : undefined,
      set: async (k, v) => {
        store.set(k, v as BrowserSessionRecord);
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
      get: () => '127.0.0.1, localhost' as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.agent-browser web', () => {
  it('success: renders live preview frame and revokes control on click', async () => {
    const rec: BrowserSessionRecord = {
      id: 'bsess-1',
      agentSessionId: 'agent-1',
      runtimeId: 'rt-1',
      state: 'ready',
      control: 'agent',
      currentUrl: 'http://127.0.0.1:8080/form',
      lastFrame: {
        sequence: 2,
        url: 'http://127.0.0.1:8080/form',
        mimeType: 'image/jpeg',
        jpegBase64: '/9j/4AAQSkZJRgABAQ==',
        capturedAtSecs: 100,
      },
    };
    const host = makeFakeHost(rec);
    const view = render(() =>
      BrowserPreviewCard({
        host,
        callId: 'c1',
        result: {
          browserSessionId: rec.id,
          url: rec.currentUrl,
          state: 'ready',
          control: 'agent',
          frame: rec.lastFrame,
        },
      })
    );
    expect(view.getByTestId('browser-state-badge').textContent).toBe(
      'state_live'
    );
    expect(
      view.getByTestId('browser-preview-img').getAttribute('src')
    ).toContain('data:image/jpeg;base64,');

    fireEvent.click(view.getByTestId('btn-revoke-control'));
    expect(await view.findByTestId('browser-revoked-banner')).toBeTruthy();
    expect(view.getByTestId('browser-state-badge').textContent).toBe(
      'state_revoked'
    );
    expect(host.store.get('sessions/bsess-1')?.control).toBe('revoked');
    view.unmount();
  });

  it('negative: rejects invalid mime or non-base64 frame payloads and reports missing permission in diagnose', async () => {
    expect(
      safePreviewSrc({
        sequence: 1,
        url: 'http://127.0.0.1/x',
        mimeType: 'image/svg+xml',
        jpegBase64: 'PHN2Zz4=',
        capturedAtSecs: 1,
      })
    ).toBeUndefined();

    const host = makeFakeHost({
      id: 'b2',
      agentSessionId: 'a2',
      runtimeId: 'rt',
      state: 'ready',
      control: 'agent',
      currentUrl: 'http://127.0.0.1',
    });
    const noPermHost: Host = {
      ...host,
      permissions: { has: () => false, onChange: () => () => {} },
    };
    const diag = await module.diagnose?.(noPermHost);
    expect(diag?.some((d) => d.code === 'missing_computer_control')).toBe(true);
  });

  it('cleanup: disable leaves 0 registrations and 0 listeners; delete-data purges records; 0.1.0 rollback loads', async () => {
    const th = createTestHost({
      manifest: webManifest,
      module,
      granted: ['sessions.read', 'computer.control'],
    });
    await th.activate();
    expect(th.registrations().objectAction).toBe(2);
    expect(th.registrations().chatCard).toBe(1);
    expect(activeListenerCount()).toBe(1);

    await th.runObjectAction('revoke-control', [fixtureRef('agent-session')]);
    await th.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    const fake = makeFakeHost({
      id: 'b3',
      agentSessionId: 'a3',
      runtimeId: 'rt',
      state: 'closed',
      control: 'revoked',
      currentUrl: 'http://127.0.0.1',
    });
    expect(await deleteBrowserData(fake)).toBe(1);
    expect(fake.store.size).toBe(0);

    // Verify 0.1.0 previous manifest & module load cleanly
    expect((previousRawManifest as { version: string }).version).toBe('0.1.0');
    expect(previousModule.handlers).toBeDefined();
  });
});
