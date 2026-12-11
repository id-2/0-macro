// Web unit tests for `rox.agent.action-review`: success, critical negative display, diagnose, cleanup.

import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import {
  createTestHost,
  ExtensionError,
} from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module from './index';
import { loadReviews } from './model';
import { refreshSubscribers } from './refresh';
import rawManifest from './rox-extension.json';
import { ReviewCard, ReviewPanel } from './views';

const SESSION = '0190a000-0000-7000-8000-000000000111';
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

function fakeHost(
  visible: string[],
  granted: Set<string>
): Host & { reads: string[] } {
  const reads: string[] = [];
  const store = new Map<string, unknown>([
    [`session/${SESSION}/reviews`, ['c-forbidden']],
    [
      `review/${SESSION}/c-forbidden`,
      {
        callId: 'c-forbidden',
        sessionId: SESSION,
        toolName: 'write_file',
        modelDecision: 'allow',
        risk: 'low',
        reason: null,
        hostVerdict: 'refuse',
        effectiveVerdict: 'refuse',
      },
    ],
  ]);
  return {
    reads,
    context: {
      packageId: 'rox.agent.action-review',
      version: '0.1.1',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      toast: () => {},
      t: (k) => k,
      openBeside: async () => {},
    },
    data: {
      sessions: {
        get: async (id: string) => {
          if (!visible.includes(id)) throw new ExtensionError('not_found');
          return {
            ref: { type: 'agent-session', id, title: id },
            status: 'running',
          };
        },
      },
    } as unknown as Host['data'],
    storage: {
      get: async (k: string) => {
        reads.push(k);
        return store.has(k)
          ? ({ value: store.get(k), revision: 1 } as never)
          : undefined;
      },
      set: async () => ({ revision: 1 }),
      delete: async () => {},
      list: async () => [...store.keys()],
    },
    permissions: { has: (c) => granted.has(c), onChange: () => () => {} },
    settings: {
      get: () => 'recommend-and-hold' as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.agent.action-review web', () => {
  it('success: renders held recommendation and host-refused audit row safely', async () => {
    const host = fakeHost([SESSION], new Set(['sessions.read', 'model.call']));
    const items = await loadReviews(host, SESSION);
    expect(items[0]?.effectiveVerdict).toBe('refuse');

    const card = render(() =>
      ReviewCard({
        host,
        callId: 'c1',
        result: {
          sessionId: SESSION,
          reviews: [
            {
              callId: 'c-hold',
              sessionId: SESSION,
              toolName: 'write_file',
              modelDecision: 'deny',
              risk: 'medium',
              reason: '<script>alert(1)</script>external write',
              hostVerdict: 'run',
              effectiveVerdict: 'prompt',
            },
            items[0]!,
          ],
        },
      })
    );
    expect(card.container.querySelector('script')).toBeNull();
    expect(card.getByTestId('review-row-c-hold').textContent).toContain(
      'external write'
    );
    expect(card.getByTestId('review-row-c-forbidden').textContent).toContain(
      'ui_effective_refuse'
    );
    card.unmount();

    const panel = render(() =>
      ReviewPanel({
        host,
        target: { type: 'agent-session', id: SESSION, title: 's' },
      })
    );
    expect(await panel.findByText('ui_effective_refuse')).toBeTruthy();
    panel.unmount();
  });

  it('negative: refuses inaccessible session before storage read and flags revoked model.call', async () => {
    const host = fakeHost([], new Set(['sessions.read']));
    await expect(loadReviews(host, SESSION)).rejects.toMatchObject({
      code: 'not_found',
    });
    expect(host.reads).toEqual([]);

    const issues = await module.diagnose?.(host);
    expect(issues?.map((i) => i.messageKey)).toEqual([
      'diag_model_call_missing',
    ]);
  });

  it('cleanup: disable clears all registrations and listeners cleanly', async () => {
    const testHost = createTestHost({
      manifest: webManifest,
      module,
      granted: ['sessions.read', 'model.call'],
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      chatCard: 1,
      panel: 1,
      settingsPage: 1,
      eventHandler: 1,
    });
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(refreshSubscribers()).toBe(0);
    expect(
      await testHost.emit({
        name: 'session.updated',
        payload: { sessionId: SESSION },
      })
    ).toBe(0);
  });
});
