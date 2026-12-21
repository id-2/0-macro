// Client-side model for `rox.agent-browser` (B01).
import type { Host } from '@rox-one/extension-sdk';

export const MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX = 1568;
export const MAX_PREVIEW_BASE64_CHARS = 700_000;

/** Blocked URL schemes aligned with `roxd/src/executor/browser.rs`. */
export const BLOCKED_URL_SCHEMES: readonly string[] = [
  'file:',
  'chrome:',
  'chrome-extension:',
  'edge:',
  'about:',
  'javascript:',
  'data:',
  'blob:',
  'tauri:',
  'view-source:',
];

/** Cloud metadata endpoints always refused regardless of allowlist. */
export const BLOCKED_METADATA_HOSTS: readonly string[] = [
  '169.254.169.254',
  'metadata.google.internal',
  '[fd00:ec2::254]',
];

export type BrowserSessionState = 'ready' | 'stopped' | 'closed';
export type BrowserControlState = 'agent' | 'user' | 'revoked';

export interface AccessibilityRef {
  readonly refId: string;
  readonly role: string;
  readonly name: string;
  readonly value?: string;
  readonly focusable?: boolean;
  readonly disabled?: boolean;
}

export interface PreviewFrame {
  readonly sequence: number;
  readonly url: string;
  readonly mimeType: string;
  readonly jpegBase64: string;
  readonly capturedAtSecs: number;
  readonly width?: number;
  readonly height?: number;
  readonly mime?: string;
  readonly dataBase64?: string;
}

export interface BrowserPendingAction {
  readonly action: 'navigate' | 'click' | 'fill' | 'submit';
  readonly refId?: string;
  readonly url?: string;
  readonly value?: string;
  readonly requestedAtSecs: number;
}

export interface BrowserSessionRecord {
  readonly id: string;
  readonly tabId?: string;
  readonly agentSessionId: string;
  readonly runtimeId: string;
  readonly state: BrowserSessionState;
  readonly control: BrowserControlState;
  readonly currentUrl: string;
  readonly title?: string;
  readonly lastFrame?: PreviewFrame;
  readonly refs?: readonly AccessibilityRef[];
  readonly pendingAction?: BrowserPendingAction;
}

export interface BrowserCardResult {
  readonly browserSessionId?: string;
  readonly tabId?: string;
  readonly url: string;
  readonly title?: string;
  readonly outputText?: string;
  readonly state?: BrowserSessionState;
  readonly control?: BrowserControlState;
  readonly frame?: PreviewFrame;
  readonly refs?: readonly AccessibilityRef[];
  readonly errorKey?: string;
}

export function parseAllowedHosts(raw: string): string[] {
  return raw
    .split(',')
    .map((h) => h.trim().toLowerCase())
    .filter((h) => h.length > 0);
}

/** Strict URL validation aligned with `roxd/src/executor/browser.rs`. */
export function isAllowedBrowserUrl(
  rawUrl: string,
  allowedHosts: readonly string[]
):
  | { ok: true; url: string }
  | { ok: false; reasonKey: 'error_host_not_allowed' } {
  const trimmed = rawUrl.trim();
  const lower = trimmed.toLowerCase();
  for (const scheme of BLOCKED_URL_SCHEMES) {
    if (lower.startsWith(scheme)) {
      return { ok: false, reasonKey: 'error_host_not_allowed' };
    }
  }
  let isHttp = false;
  let rest = '';
  if (lower.startsWith('https://')) {
    rest = lower.slice('https://'.length);
  } else if (lower.startsWith('http://')) {
    isHttp = true;
    rest = lower.slice('http://'.length);
  } else {
    return { ok: false, reasonKey: 'error_host_not_allowed' };
  }
  const authority = rest.split(/[/?#]/, 1)[0] ?? '';
  if (authority.length === 0 || authority.includes('@')) {
    return { ok: false, reasonKey: 'error_host_not_allowed' };
  }
  const host = authority.startsWith('[')
    ? `${authority.split(']', 1)[0] ?? ''}]`
    : (authority.split(':', 1)[0] ?? '');
  if (host.length === 0 || host === ']') {
    return { ok: false, reasonKey: 'error_host_not_allowed' };
  }
  if (
    isHttp &&
    host !== 'localhost' &&
    host !== '127.0.0.1' &&
    host !== '[::1]'
  ) {
    return { ok: false, reasonKey: 'error_host_not_allowed' };
  }
  if (BLOCKED_METADATA_HOSTS.includes(host)) {
    return { ok: false, reasonKey: 'error_host_not_allowed' };
  }
  const unbracketed =
    host.startsWith('[') && host.endsWith(']') ? host.slice(1, -1) : host;
  const permitted = allowedHosts.some((raw) => {
    const pattern = raw.trim().toLowerCase();
    if (pattern.length === 0) return false;
    if (pattern.startsWith('*.')) {
      const suffix = pattern.slice(2);
      return (
        unbracketed.endsWith(`.${suffix}`) &&
        unbracketed.length > suffix.length + 1
      );
    }
    return host === pattern || unbracketed === pattern;
  });
  if (!permitted) {
    return { ok: false, reasonKey: 'error_host_not_allowed' };
  }
  return { ok: true, url: trimmed };
}

/** Strict JPEG/PNG base64 guard for rendering a preview data URL safely. */
export function safePreviewSrc(
  frame: PreviewFrame | undefined
): string | undefined {
  if (!frame) return undefined;
  if (
    (frame.width !== undefined &&
      frame.width > MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX) ||
    (frame.height !== undefined &&
      frame.height > MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX)
  ) {
    return undefined;
  }
  const mime = frame.mime ?? frame.mimeType;
  if (mime !== 'image/jpeg' && mime !== 'image/png') return undefined;
  const data = frame.dataBase64 ?? frame.jpegBase64;
  if (data.length === 0 || data.length > MAX_PREVIEW_BASE64_CHARS) {
    return undefined;
  }
  if (!/^[A-Za-z0-9+/=]+$/.test(data)) return undefined;
  return `data:${mime};base64,${data}`;
}

export async function markSessionControl(
  host: Host,
  browserSessionId: string,
  control: BrowserControlState
): Promise<BrowserSessionRecord | undefined> {
  const key = `sessions/${browserSessionId}`;
  const stored = await host.storage.get<BrowserSessionRecord>(key);
  if (!stored) return undefined;
  if (stored.value.control === 'revoked' && control !== 'revoked') {
    return stored.value;
  }
  const updated: BrowserSessionRecord = {
    ...stored.value,
    control,
    state: control === 'revoked' ? 'stopped' : stored.value.state,
  };
  await host.storage.set(key, updated, { ifRevision: stored.revision });
  return updated;
}

export async function queueBrowserAction(
  host: Host,
  browserSessionId: string,
  action: BrowserPendingAction,
  allowedHosts: readonly string[]
): Promise<
  { ok: true; record: BrowserSessionRecord } | { ok: false; errorKey: string }
> {
  if (action.action === 'navigate') {
    const checked = isAllowedBrowserUrl(action.url ?? '', allowedHosts);
    if (!checked.ok) {
      return { ok: false, errorKey: checked.reasonKey };
    }
  }
  const key = `sessions/${browserSessionId}`;
  const stored = await host.storage.get<BrowserSessionRecord>(key);
  if (!stored) {
    return { ok: false, errorKey: 'error_executor_unavailable' };
  }
  if (stored.value.control === 'revoked') {
    return { ok: false, errorKey: 'error_control_revoked' };
  }
  if (stored.value.control !== 'agent' || stored.value.state !== 'ready') {
    return { ok: false, errorKey: 'error_action_blocked' };
  }
  const updated: BrowserSessionRecord = {
    ...stored.value,
    currentUrl:
      action.action === 'navigate' && action.url
        ? action.url.trim()
        : stored.value.currentUrl,
    pendingAction: action,
  };
  await host.storage.set(key, updated, { ifRevision: stored.revision });
  return { ok: true, record: updated };
}

export async function listActiveBrowserSessions(
  host: Host
): Promise<BrowserSessionRecord[]> {
  const keys = await host.storage.list({ prefix: 'sessions/' });
  const records: BrowserSessionRecord[] = [];
  for (const key of keys) {
    const stored = await host.storage.get<BrowserSessionRecord>(key);
    if (
      stored &&
      stored.value.state === 'ready' &&
      stored.value.control !== 'revoked'
    ) {
      records.push(stored.value);
    }
  }
  return records;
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
