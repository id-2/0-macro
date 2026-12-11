// Client model for `rox.session-handoff` (B15): preview, credential scrubbing,
// deterministic handoff key, confirmation guard, and delete-data.

import type { Host } from '@macro-inc/extension-sdk';

export interface ExcludedEntry {
  readonly kind: string;
  readonly label: string;
  readonly reason: 'credential' | 'no_access' | 'too_large';
}

export interface HandoffSummary {
  readonly handoffId: string;
  readonly sourceSessionId: string;
  readonly targetSessionId: string;
  readonly fromTurn: number;
  readonly toTurn: number;
  readonly status: 'created' | 'picked_up' | 'failed';
  readonly excluded: readonly ExcludedEntry[];
}

const SECRET_RE = /\b(API_KEY|TOKEN|SECRET_KEY|PASSWORD)=([^\s'"]+)/gi;
const RAW_TOKEN_RE =
  /\b(rox_test_secret_[A-Za-z0-9_-]+|sk-[A-Za-z0-9_-]+|ghp_[A-Za-z0-9_-]+)\b/g;

export function scrubPreviewText(text: string): {
  clean: string;
  redactedCount: number;
} {
  let redactedCount = 0;
  const pass1 = text.replace(SECRET_RE, (_m, k: string) => {
    redactedCount += 1;
    return `${k}=[redacted]`;
  });
  const pass2 = pass1.replace(RAW_TOKEN_RE, () => {
    redactedCount += 1;
    return '[redacted]';
  });
  return { clean: pass2, redactedCount };
}

export async function deleteAllHandoffData(host: Host): Promise<number> {
  const keys = await host.storage.list();
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
