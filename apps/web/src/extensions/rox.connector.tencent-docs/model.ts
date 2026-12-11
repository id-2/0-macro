// Model helpers for `rox.connector.tencent-docs` (D29).

import type { Host } from '@macro-inc/extension-sdk';
import type { AccessMode } from './policy';

export interface TencentTableData {
  readonly docId: string;
  readonly title: string;
  readonly headers: readonly string[];
  readonly rows: readonly (readonly string[])[];
  readonly accessMode: AccessMode;
}

export function currentAccessMode(host: Host): AccessMode {
  return host.settings.get('access-mode') === 'read-write'
    ? 'read-write'
    : 'read-only';
}

export function extractTableData(
  result: unknown
): TencentTableData | undefined {
  if (typeof result !== 'object' || result === null) return undefined;
  const container =
    'data' in result ? (result as { data?: unknown }).data : result;
  if (typeof container !== 'object' || container === null) return undefined;
  const obj = container as Record<string, unknown>;
  if (
    typeof obj.docId !== 'string' ||
    typeof obj.title !== 'string' ||
    !Array.isArray(obj.rows)
  ) {
    return undefined;
  }
  const headers = Array.isArray(obj.headers) ? obj.headers.map(String) : [];
  const rows = obj.rows
    .filter((r): r is unknown[] => Array.isArray(r))
    .map((r) => r.map(String));
  return {
    docId: obj.docId,
    title: obj.title,
    headers,
    rows,
    accessMode: obj.accessMode === 'read-write' ? 'read-write' : 'read-only',
  };
}

export async function diagnoseTencentDocs(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  if (!host.permissions.has('connections.use')) {
    return [{ code: 'consent_revoked', messageKey: 'error_auth_incomplete' }];
  }
  return [];
}
