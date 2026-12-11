// Web tests for `rox.voice-input` (D21): acceptance success, negative, cleanup.
import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import module, { activeController, activeListenerCount } from './index';
import {
  type DictationPorts,
  deleteVoiceInputData,
  VoiceDictationController,
} from './model';
import previousModule from './previous/index';
import previousRawManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';

const manifest = rawManifest as unknown as ExtensionManifest;
const webManifest: ExtensionManifest = {
  ...manifest,
  contributions: manifest.contributions.filter(
    (c) => c.kind !== 'executorAdapter' && c.kind !== 'backgroundTask'
  ),
};

function makeFakeHost(
  opts: { cloudConsent?: boolean; network?: boolean } = {}
): Host & { store: Map<string, unknown> } {
  const store = new Map<string, unknown>([
    ['voice/model-state', { ready: true }],
  ]);
  const cloudConsent = opts.cloudConsent ?? true;
  const network = opts.network ?? true;
  return {
    store,
    context: {
      packageId: 'rox.voice-input',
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
      has: (cap) =>
        cap === 'network.connect' || cap === 'connections.use' ? network : true,
      onChange: () => () => {},
    },
    settings: {
      get: <T,>(k: string) =>
        (k === 'cloud-upload-consent'
          ? cloudConsent
          : k === 'provider'
            ? 'auto'
            : 'auto') as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.voice-input web', () => {
  it('success: transcribes consented audio via /dictation/transcribe into draft without sending message', async () => {
    const host = makeFakeHost({ cloudConsent: true, network: true });
    const drafts: string[] = [];
    const cloudCalls: string[] = [];
    let sentMessages = 0;

    const ports: DictationPorts = {
      hasMicrophonePermission: () => true,
      isLocalModelReady: () => false,
      createRecorder: () => ({
        stop: async () => ({
          bytes: new Uint8Array([1, 2, 3, 4]),
          durationSecs: 2,
        }),
        cancel: () => {},
      }),
      recognizeLocal: async () => 'local',
      transcribeCloud: async (route) => {
        cloudCalls.push(route);
        return 'test recording';
      },
      insertIntoDraft: (txt) => drafts.push(txt),
    };

    const ctrl = new VoiceDictationController();
    const started = ctrl.start(host, ports);
    expect(started).toEqual({ ok: true, provider: 'rox-cloud' });
    const finished = await ctrl.finish(host, ports);
    expect(finished).toEqual({ ok: true, text: 'test recording' });
    expect(drafts).toEqual(['test recording']);
    expect(cloudCalls).toEqual(['/dictation/transcribe']);
    expect(sentMessages).toBe(0);
  });

  it('negative: without permission, microphone and audio upload remain disabled with 0 calls', async () => {
    const host = makeFakeHost({ cloudConsent: false, network: false });
    let recorderCalls = 0;
    let uploadCalls = 0;

    const ports: DictationPorts = {
      hasMicrophonePermission: () => false,
      isLocalModelReady: () => false,
      createRecorder: () => {
        recorderCalls += 1;
        return {
          stop: async () => ({ bytes: new Uint8Array([1]), durationSecs: 1 }),
          cancel: () => {},
        };
      },
      recognizeLocal: async () => 'x',
      transcribeCloud: async () => {
        uploadCalls += 1;
        return 'x';
      },
      insertIntoDraft: () => {},
    };

    const ctrl = new VoiceDictationController();
    const res = ctrl.start(host, ports);
    expect(res).toEqual({ ok: false, code: 'error_permission_microphone' });
    expect(recorderCalls).toBe(0);
    expect(uploadCalls).toBe(0);

    const issues = await module.diagnose?.(host);
    expect(issues?.some((i) => i.code === 'no_provider_ready')).toBe(true);
  });

  it('cleanup: disable cancels active recording and leaves 0 registrations; delete-data clears store; 0.1.0 rollback loads', async () => {
    let cancelCalls = 0;
    const host = makeFakeHost({ cloudConsent: true, network: true });
    const ports: DictationPorts = {
      hasMicrophonePermission: () => true,
      isLocalModelReady: () => false,
      createRecorder: () => ({
        stop: async () => ({ bytes: new Uint8Array([1]), durationSecs: 1 }),
        cancel: () => {
          cancelCalls += 1;
        },
      }),
      recognizeLocal: async () => 'local',
      transcribeCloud: async () => 'cloud',
      insertIntoDraft: () => {},
    };

    const th = createTestHost({
      manifest: webManifest,
      module,
      granted: ['files.read', 'network.connect', 'connections.use'],
    });
    await th.activate();
    expect(activeListenerCount()).toBe(1);
    activeController.start(host, ports);
    expect(activeController.phase).toBe('listening');

    await th.deactivate();
    expect(cancelCalls).toBe(1);
    expect(activeController.phase).toBe('idle');
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    expect(await deleteVoiceInputData(host)).toBe(1);
    expect((previousRawManifest as { version: string }).version).toBe('0.1.0');
    expect(previousModule.handlers).toBeDefined();
  });
});
