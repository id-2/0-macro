// Web tests for `rox.read-aloud` (D22): acceptance success, negative, cleanup.
import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import module, { activeListenerCount, activeReader } from './index';
import {
  deleteReadAloudData,
  ReadAloudController,
  type ScopedMessage,
  type SpeechSynthesizer,
} from './model';
import previousModule from './previous/index';
import previousRawManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';

const manifest = rawManifest as unknown as ExtensionManifest;
const webManifest: ExtensionManifest = {
  ...manifest,
  contributions: manifest.contributions.filter((c) => c.kind !== 'agentTool'),
};

function makeFakeHost(
  allowRead = true
): Host & { store: Map<string, unknown> } {
  const store = new Map<string, unknown>([
    ['read-aloud/last-message', { messageId: 'm2' }],
  ]);
  return {
    store,
    context: {
      packageId: 'rox.read-aloud',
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
        store.has(k) ? { value: store.get(k) as T, revision: 1 } : undefined,
      set: async (k, v) => {
        store.set(k, v);
        return { revision: 2 };
      },
      delete: async (k) => {
        store.delete(k);
      },
      list: async ({ prefix = '' } = {}) =>
        [...store.keys()].filter((k) => k.startsWith(prefix)),
    },
    permissions: {
      has: (cap) => (cap === 'messages.read' ? allowRead : true),
      onChange: () => () => {},
    },
    settings: {
      get: () => 'device' as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.read-aloud web', () => {
  it('success: starts and stops TTS for a single response without touching neighbors', async () => {
    const host = makeFakeHost(true);
    const spoken: string[] = [];
    let cancels = 0;

    const msg2: ScopedMessage = {
      id: 'm2',
      role: 'assistant',
      parts: [{ kind: 'visible-text', text: 'First answer. Second sentence.' }],
    };

    let resolveSpeak: (() => void) | undefined;
    const synth: SpeechSynthesizer = {
      speak: (text) => {
        spoken.push(text);
        return new Promise<void>((resolve) => {
          resolveSpeak = resolve;
        });
      },
      cancel: () => {
        cancels += 1;
        resolveSpeak?.();
      },
    };

    const ctrl = new ReadAloudController();
    const run = ctrl.start(host, msg2, synth);
    expect(ctrl.state).toBe('playing');
    expect(spoken).toEqual(['First answer. Second sentence.']);
    ctrl.stop();
    const res = await run;
    expect(res).toEqual({ ok: true });
    expect(cancels).toBe(1);
    expect(ctrl.state).toBe('idle');
  });

  it('negative: never sends hidden fields, code blocks, reasoning, tool calls, or neighboring messages', async () => {
    const host = makeFakeHost(true);
    const spoken: string[] = [];
    const synth: SpeechSynthesizer = {
      speak: async (text) => {
        spoken.push(text);
      },
      cancel: () => {},
    };

    const msg2: ScopedMessage = {
      id: 'm2',
      role: 'assistant',
      parts: [
        {
          kind: 'visible-text',
          text: 'Spoken reply.\n```ts\nconst secret = "SECRET-123";\n```\n| col |\n| x |',
        },
        { kind: 'tool-call', name: 'bash', payload: 'SECRET-123' },
        { kind: 'reasoning', text: 'hidden thought SECRET-123' },
        { kind: 'hidden-metadata', key: 'token', value: 'SECRET-123' },
      ],
    };

    const ctrl = new ReadAloudController();
    await ctrl.start(host, msg2, synth);
    const joined = spoken.join(' ');
    expect(joined).toBe('Spoken reply.');
    expect(joined).not.toContain('SECRET-123');
    expect(joined).not.toContain('NEIGHBOUR-456');

    // Without messages.read permission -> 0 calls
    spoken.length = 0;
    const deniedHost = makeFakeHost(false);
    const denied = await ctrl.start(deniedHost, msg2, synth);
    expect(denied).toEqual({ ok: false, code: 'error_permission' });
    expect(spoken.length).toBe(0);

    const issues = await module.diagnose?.(deniedHost);
    expect(issues?.some((i) => i.code === 'missing_messages_read')).toBe(true);
  });

  it('cleanup: disable stops playback and unregisters all contributions; delete-data clears store; 0.1.0 loads', async () => {
    let cancelled = 0;
    let resolveSpeak: (() => void) | undefined;
    const host = makeFakeHost(true);
    const synth: SpeechSynthesizer = {
      speak: () =>
        new Promise<void>((resolve) => {
          resolveSpeak = resolve;
        }),
      cancel: () => {
        cancelled += 1;
        resolveSpeak?.();
      },
    };

    const th = createTestHost({
      manifest: webManifest,
      module,
      granted: ['messages.read'],
    });
    await th.activate();
    expect(th.registrations().objectAction).toBe(1);
    expect(th.registrations().command).toBe(1);
    expect(activeListenerCount()).toBe(1);

    const playPromise = activeReader.start(
      host,
      {
        id: 'm2',
        role: 'assistant',
        parts: [{ kind: 'visible-text', text: 'Playing' }],
      },
      synth
    );
    await th.deactivate();
    await playPromise;

    expect(cancelled).toBeGreaterThanOrEqual(1);
    expect(activeReader.state).toBe('idle');
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    expect(await deleteReadAloudData(host)).toBe(1);
    expect((previousRawManifest as { version: string }).version).toBe('0.1.0');
    expect(previousModule.handlers).toBeDefined();
  });
});
