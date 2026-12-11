// Client-side model for `rox.agent-browser` (B01).
import type { Host } from '@macro-inc/extension-sdk';

export type BrowserSessionState = 'ready' | 'stopped' | 'closed';
export type BrowserControlState = 'agent' | 'user' | 'revoked';

export interface PreviewFrame {
  readonly sequence: number;
  readonly url: string;
  readonly mimeType: string;
  readonly jpegBase64: string;
  readonly capturedAtSecs: number;
}

export interface BrowserSessionRecord {
  readonly id: string;
  readonly agentSessionId: string;
  readonly runtimeId: string;
  readonly state: BrowserSessionState;
  readonly control: BrowserControlState;
  readonly currentUrl: string;
  readonly lastFrame?: PreviewFrame;
}

export interface BrowserCardResult {
  readonly browserSessionId?: string;
  readonly url: string;
  readonly outputText?: string;
  readonly state?: BrowserSessionState;
  readonly control?: BrowserControlState;
  readonly frame?: PreviewFrame;
}

export function parseAllowedHosts(raw: string): string[] {
  return raw
    .split(',')
    .map((h) => h.trim().toLowerCase())
    .filter((h) => h.length > 0);
}

/** Strict JPEG base64 guard for rendering a preview data URL safely. */
export function safePreviewSrc(
  frame: PreviewFrame | undefined
): string | undefined {
  if (!frame || frame.mimeType !== 'image/jpeg') return undefined;
  if (frame.jpegBase64.length === 0 || frame.jpegBase64.length > 700_000)
    return undefined;
  if (!/^[A-Za-z0-9+/=]+$/.test(frame.jpegBase64)) return undefined;
  return `data:image/jpeg;base64,${frame.jpegBase64}`;
}

export async function markSessionControl(
  host: Host,
  browserSessionId: string,
  control: BrowserControlState
): Promise<BrowserSessionRecord | undefined> {
  const key = `sessions/${browserSessionId}`;
  const stored = await host.storage.get<BrowserSessionRecord>(key);
  if (!stored) return undefined;
  const updated: BrowserSessionRecord = {
    ...stored.value,
    control,
    state: control === 'revoked' ? 'stopped' : stored.value.state,
  };
  await host.storage.set(key, updated, { ifRevision: stored.revision });
  return updated;
}

export async function revokeAllSessions(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'sessions/' });
  let count = 0;
  for (const key of keys) {
    const stored = await host.storage.get<BrowserSessionRecord>(key);
    if (!stored || stored.value.control === 'revoked') continue;
    await host.storage.set(
      key,
      { ...stored.value, control: 'revoked', state: 'stopped' },
      { ifRevision: stored.revision }
    );
    count += 1;
  }
  return count;
}

export async function deleteBrowserData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'sessions/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
