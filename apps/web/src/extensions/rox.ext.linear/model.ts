// Model helpers for `rox.ext.linear` (D17).

import type { Host } from '@macro-inc/extension-sdk';

export interface LinearIssueData {
  readonly key: string;
  readonly title: string;
  readonly state?: string;
  readonly assignee?: string;
  readonly priority?: string;
  readonly labels?: readonly string[];
  readonly url?: string;
}

const LINEAR_KEY_RE = /^[A-Z][A-Z0-9]{0,9}-[1-9][0-9]{0,6}$/;

export function isValidIssueKey(raw: string): boolean {
  return LINEAR_KEY_RE.test(raw.trim().toUpperCase());
}

export function safeHttpsUrl(raw: unknown): string | undefined {
  if (typeof raw !== 'string') return undefined;
  const trimmed = raw.trim();
  if (!trimmed.startsWith('https://')) return undefined;
  try {
    const parsed = new URL(trimmed);
    return parsed.protocol === 'https:' ? parsed.toString() : undefined;
  } catch {
    return undefined;
  }
}

export function extractIssueData(result: unknown): LinearIssueData | undefined {
  if (typeof result !== 'object' || result === null) return undefined;
  const container =
    'data' in result ? (result as { data?: unknown }).data : result;
  if (typeof container !== 'object' || container === null) return undefined;
  const obj = container as Record<string, unknown>;
  if (typeof obj.key !== 'string' || typeof obj.title !== 'string')
    return undefined;
  return {
    key: obj.key,
    title: obj.title,
    state: typeof obj.state === 'string' ? obj.state : undefined,
    assignee: typeof obj.assignee === 'string' ? obj.assignee : undefined,
    priority: typeof obj.priority === 'string' ? obj.priority : undefined,
    labels: Array.isArray(obj.labels)
      ? obj.labels.filter((x): x is string => typeof x === 'string')
      : undefined,
    url: safeHttpsUrl(obj.url),
  };
}

export async function diagnoseLinear(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  if (!host.permissions.has('connections.use')) {
    return [{ code: 'consent_revoked', messageKey: 'error_consent_revoked' }];
  }
  return [];
}
