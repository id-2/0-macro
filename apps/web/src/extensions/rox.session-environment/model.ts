// Client-side model for `rox.session-environment` (D04).
import type { Host } from '@macro-inc/extension-sdk';

export type LeaseStatus = 'connected' | 'disconnected' | 'revoked' | 'closed';

export interface EnvironmentSelection {
  readonly sessionId: string;
  readonly hostAlias: string;
  readonly remoteCwd: string;
  readonly hostKeyFingerprint: string;
  readonly leaseId: string;
  readonly status: LeaseStatus;
  readonly selectedAtSecs: number;
}

export function parseHostAllowlist(raw: string): string[] {
  return raw
    .split(',')
    .map((h) => h.trim())
    .filter((h) => h.length > 0);
}

export function parsePinnedHostKeys(raw: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const entry of raw.split(';')) {
    const trimmed = entry.trim();
    const eq = trimmed.indexOf('=');
    if (eq > 0) {
      const host = trimmed.slice(0, eq).trim();
      const fp = trimmed.slice(eq + 1).trim();
      if (host && fp) out[host] = fp;
    }
  }
  return out;
}

export async function loadEnvironment(
  host: Host,
  sessionId: string
): Promise<EnvironmentSelection | undefined> {
  const stored = await host.storage.get<EnvironmentSelection>(
    `env/${sessionId}`
  );
  return stored?.value;
}

export async function revokeAllSelections(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'env/' });
  let count = 0;
  for (const key of keys) {
    const stored = await host.storage.get<EnvironmentSelection>(key);
    if (
      !stored ||
      stored.value.status === 'revoked' ||
      stored.value.status === 'closed'
    )
      continue;
    await host.storage.set(
      key,
      { ...stored.value, status: 'revoked' },
      { ifRevision: stored.revision }
    );
    count += 1;
  }
  return count;
}

export async function deleteSessionEnvData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'env/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
