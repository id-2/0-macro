// Client-side dictation controller & provider resolver for `rox.voice-input` (D21).
import type { Host } from '@macro-inc/extension-sdk';

export type ProviderPreference = 'auto' | 'local' | 'rox-cloud';
export type ResolvedProvider = 'local' | 'rox-cloud';
export type DictationPhase = 'idle' | 'listening' | 'finishing';

export interface RecorderHandle {
  stop(): Promise<{ bytes: Uint8Array; durationSecs: number }>;
  cancel(): void;
}

export interface DictationPorts {
  hasMicrophonePermission(): boolean;
  isLocalModelReady(): boolean;
  createRecorder(): RecorderHandle;
  recognizeLocal(bytes: Uint8Array, signal: AbortSignal): Promise<string>;
  transcribeCloud(
    route: '/dictation/transcribe',
    bytes: Uint8Array,
    signal: AbortSignal
  ): Promise<string>;
  insertIntoDraft(text: string): void;
}

export function resolveProvider(
  host: Host,
  localReady: boolean
): ResolvedProvider | { error: 'model_missing' | 'permission_denied' } {
  const pref =
    (host.settings.get<string>('provider') as ProviderPreference) ?? 'auto';
  const cloudConsent =
    host.settings.get<boolean>('cloud-upload-consent') === true;
  const cloudReady =
    cloudConsent &&
    host.permissions.has('network.connect') &&
    host.permissions.has('connections.use');

  if (pref === 'local')
    return localReady ? 'local' : { error: 'model_missing' };
  if (pref === 'rox-cloud')
    return cloudReady ? 'rox-cloud' : { error: 'permission_denied' };
  if (localReady) return 'local';
  if (cloudReady) return 'rox-cloud';
  return { error: 'permission_denied' };
}

export class VoiceDictationController {
  phase: DictationPhase = 'idle';
  private activeRecorder: RecorderHandle | null = null;
  private activeAbort: AbortController | null = null;
  private chosenProvider: ResolvedProvider | null = null;

  start(
    host: Host,
    ports: DictationPorts
  ): { ok: true; provider: ResolvedProvider } | { ok: false; code: string } {
    if (!ports.hasMicrophonePermission()) {
      return { ok: false, code: 'error_permission_microphone' };
    }
    const resolved = resolveProvider(host, ports.isLocalModelReady());
    if (typeof resolved !== 'string') {
      return {
        ok: false,
        code:
          resolved.error === 'model_missing'
            ? 'error_model_missing'
            : 'error_permission_upload',
      };
    }
    this.chosenProvider = resolved;
    this.activeAbort = new AbortController();
    this.activeRecorder = ports.createRecorder();
    this.phase = 'listening';
    return { ok: true, provider: resolved };
  }

  async finish(
    host: Host,
    ports: DictationPorts
  ): Promise<{ ok: true; text: string } | { ok: false; code: string }> {
    if (
      this.phase !== 'listening' ||
      !this.activeRecorder ||
      !this.chosenProvider ||
      !this.activeAbort
    ) {
      return { ok: false, code: 'not_listening' };
    }
    this.phase = 'finishing';
    const recorder = this.activeRecorder;
    const provider = this.chosenProvider;
    const abort = this.activeAbort;
    try {
      const { bytes, durationSecs } = await recorder.stop();
      if (durationSecs > 299)
        return { ok: false, code: 'error_recording_too_long' };
      if (bytes.byteLength > 8 * 1024 * 1024)
        return { ok: false, code: 'error_recording_too_large' };
      if (abort.signal.aborted) return { ok: false, code: 'aborted' };

      let text: string;
      if (provider === 'local') {
        text = await ports.recognizeLocal(bytes, abort.signal);
      } else {
        if (
          host.settings.get<boolean>('cloud-upload-consent') !== true ||
          !host.permissions.has('network.connect')
        ) {
          abort.abort();
          return { ok: false, code: 'error_permission_upload' };
        }
        text = await ports.transcribeCloud(
          '/dictation/transcribe',
          bytes,
          abort.signal
        );
      }
      if (abort.signal.aborted) return { ok: false, code: 'aborted' };
      ports.insertIntoDraft(text);
      return { ok: true, text };
    } finally {
      this.activeRecorder = null;
      this.activeAbort = null;
      this.chosenProvider = null;
      this.phase = 'idle';
    }
  }

  cancel(): void {
    this.activeAbort?.abort();
    this.activeRecorder?.cancel();
    this.activeRecorder = null;
    this.activeAbort = null;
    this.chosenProvider = null;
    this.phase = 'idle';
  }
}

export async function deleteVoiceInputData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'voice/' });
  for (const key of keys) await host.storage.delete(key);
  return keys.length;
}
