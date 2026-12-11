// Web unit tests for `rox.ralph-loops`: success, negative, diagnose, cleanup.

import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import {
  createTestHost,
  ExtensionError,
} from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module from './index';
import { isValidMaxRounds, loadSessionRuns } from './model';
import { refreshSubscribers } from './refresh';
import rawManifest from './rox-extension.json';
import { RalphCard } from './views';

const SESSION = '0190a000-0000-7000-8000-000000000110';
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
  granted: Set<string>,
  maxRounds = 64
): Host & { reads: string[] } {
  const reads: string[] = [];
  const store = new Map<string, unknown>([
    [`session/${SESSION}/runs`, ['ralph-loop-2']],
  ]);
  return {
    reads,
    context: {
      packageId: 'rox.ralph-loops',
      version: '0.1.1',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      toast: () => {},
      t: (k, vals) => `${k}${vals ? ` ${Object.values(vals).join('/')}` : ''}`,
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
      set: async (k: string, v: unknown) => {
        store.set(k, v);
        return { revision: 2 };
      },
      delete: async (k: string) => {
        store.delete(k);
      },
      list: async () => [...store.keys()],
    },
    permissions: { has: (c) => granted.has(c), onChange: () => () => {} },
    settings: {
      get: (k: string) => (k === 'max-rounds' ? maxRounds : 16384) as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.ralph-loops web', () => {
  it('success: renders 2-pass completion card safely and reads session run index', async () => {
    const host = fakeHost(
      [SESSION],
      new Set(['sessions.read', 'sessions.start', 'sessions.write'])
    );
    const runs = await loadSessionRuns(host, SESSION);
    expect(runs).toEqual(['ralph-loop-2']);

    const card = render(() =>
      RalphCard({
        host,
        callId: 'c1',
        result: {
          runId: 'ralph-loop-2',
          agentsStarted: 2,
          roundSessionIds: ['sess-r1', 'sess-r2'],
          result: {
            status: 'complete',
            roundsStarted: 2,
            report: {
              status: 'complete',
              summary: 'All tests pass',
              evidence: ['tests pass'],
              nextSteps: [],
              blocker: '',
            },
          },
        },
      })
    );
    expect(card.getByTestId('ralph-rounds').textContent).toContain('2');
    expect(card.getByTestId('ralph-report').textContent).toContain(
      'tests pass'
    );
    card.unmount();
  });

  it('negative: blocks inaccessible session and reports revoked permissions & invalid budget in diagnose', async () => {
    const host = fakeHost([], new Set(['sessions.read']), 500);
    await expect(loadSessionRuns(host, SESSION)).rejects.toMatchObject({
      code: 'not_found',
    });
    expect(host.reads).toEqual([]);
    expect(isValidMaxRounds(500)).toBe(false);

    const issues = await module.diagnose?.(host);
    expect(issues?.map((i) => i.messageKey)).toContain(
      'diag_sessions_start_missing'
    );
    expect(issues?.map((i) => i.messageKey)).toContain(
      'diag_max_rounds_invalid'
    );
  });

  it('cleanup: disable leaves 0 registrations and 0 listeners', async () => {
    const testHost = createTestHost({
      manifest: webManifest,
      module,
      granted: ['sessions.read', 'sessions.start', 'sessions.write'],
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      chatCard: 1,
      command: 1,
      settingsPage: 1,
      eventHandler: 1,
    });
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(refreshSubscribers()).toBe(0);
    await expect(testHost.runCommand('stop-ralph-run')).rejects.toMatchObject({
      code: 'deactivated',
    });
  });
});
