// Web tests for `rox.session-handoff` (B15): card provenance, credential scrub,
// cleanup on disable, delete-data, diagnose, and rollback 0.1.0.

import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import moduleCurrent from './index';
import { deleteAllHandoffData, scrubPreviewText } from './model';
import modulePrev from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { HandoffCard } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const prevManifest = rawPrevManifest as unknown as ExtensionManifest;
const toWebManifest = (m: ExtensionManifest): ExtensionManifest => ({
  ...m,
  contributions: m.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
});

function makeHost(perms = ['sessions.read', 'sessions.start']): Host {
  const store = new Map<string, unknown>([
    ['handoff/ho-1', { status: 'created' }],
  ]);
  return {
    context: {
      packageId: 'rox.session-handoff',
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
        store.has(k) ? { value: store.get(k) as T, revision: 1 } : undefined,
      set: async (k, v) => {
        store.set(k, v);
        return { revision: 1 };
      },
      delete: async (k) => {
        store.delete(k);
      },
      list: async (opts) =>
        [...store.keys()].filter((k) => k.startsWith(opts?.prefix ?? '')),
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

describe('rox.session-handoff web (B15)', () => {
  it('success: renders handoff card with provenance link and excluded items', () => {
    const host = makeHost();
    const card = render(() =>
      HandoffCard({
        host,
        callId: 'c1',
        result: {
          record: {
            handoffId: 'ho-1',
            sourceSessionId: 'src-1',
            targetSessionId: 'tgt-1',
            fromTurn: 2,
            toTurn: 4,
            status: 'created',
            excluded: [
              { kind: 'attachment', label: 'private.txt', reason: 'no_access' },
            ],
          },
        },
      })
    );
    expect(card.getByTestId('session-handoff-card').textContent).toContain(
      'src-1'
    );
    expect(card.getByTestId('session-handoff-card').textContent).toContain(
      'tgt-1'
    );
    expect(card.getByTestId('handoff-excluded-list').textContent).toContain(
      'private.txt'
    );
    card.unmount();
  });

  it('negative: scrubs secrets from preview text and flags revoked permissions in diagnose', async () => {
    const { clean, redactedCount } = scrubPreviewText(
      'Use API_KEY=rox_test_secret_123 and sk-abc123'
    );
    expect(clean).not.toContain('rox_test_secret_123');
    expect(clean).not.toContain('sk-abc123');
    expect(redactedCount).toBeGreaterThanOrEqual(2);

    const diags = await moduleCurrent.diagnose!(makeHost(['sessions.read']));
    expect(diags.map((d) => d.code)).toContain('permission_revoked');
  });

  it('cleanup: disable leaves 0 registrations and delete-data clears handoff records', async () => {
    const host = makeHost();
    expect(await deleteAllHandoffData(host)).toBe(1);

    const testHost = createTestHost({
      manifest: toWebManifest(manifest),
      module: moduleCurrent,
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      panel: 1,
      objectAction: 1,
      command: 1,
      chatCard: 1,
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
