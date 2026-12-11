// Model and storage helpers for `rox.connections.manager` (D15).

import type { Host } from '@macro-inc/extension-sdk';
import {
  type DraftProblem,
  isHostAllowed,
  type ServerDraft,
  validateDraft,
} from './form';

export interface ManagedServer {
  readonly serverName: string;
  readonly url: string;
  readonly enabled: boolean;
  readonly auth: 'none' | 'oauth' | 'token';
  readonly revision: number;
  readonly toolCount?: number;
  readonly lastError?: string;
}

export interface ProbeSummary {
  readonly serverName: string;
  readonly ok: boolean;
  readonly toolCount: number;
  readonly tools: readonly string[];
  readonly error?: string;
}

export const SERVERS_INDEX_KEY = 'ui/servers';

export function parseAllowedHosts(raw: unknown): string[] {
  if (typeof raw !== 'string') return [];
  return raw
    .split(',')
    .map((s) => s.trim())
    .filter((s) => s.length > 0);
}

export async function loadManagedServers(host: Host): Promise<ManagedServer[]> {
  const stored = await host.storage.get<ManagedServer[]>(SERVERS_INDEX_KEY);
  return Array.isArray(stored?.value) ? stored.value : [];
}

export async function saveManagedServer(
  host: Host,
  draft: ServerDraft,
  enabled: boolean,
  allowLoopbackForTest = false
): Promise<
  { ok: true; server: ManagedServer } | { ok: false; problems: DraftProblem[] }
> {
  const current = await loadManagedServers(host);
  const taken = current.map((s) => s.serverName);
  const allowedHosts = parseAllowedHosts(host.settings.get('allowed-hosts'));
  const problems = validateDraft(
    draft,
    taken,
    allowedHosts,
    allowLoopbackForTest
  );
  if (problems.length > 0) {
    return { ok: false, problems };
  }
  const server: ManagedServer = {
    serverName: draft.name,
    url: draft.url.trim(),
    enabled,
    auth: draft.auth,
    revision: 1,
  };
  await host.storage.set(SERVERS_INDEX_KEY, [...current, server]);
  return { ok: true, server };
}

export async function toggleManagedServer(
  host: Host,
  serverName: string,
  enabled: boolean
): Promise<ManagedServer[]> {
  const current = await loadManagedServers(host);
  const next = current.map((s) =>
    s.serverName === serverName
      ? { ...s, enabled, revision: s.revision + 1 }
      : s
  );
  await host.storage.set(SERVERS_INDEX_KEY, next);
  return next;
}

export async function removeManagedServer(
  host: Host,
  serverName: string
): Promise<ManagedServer[]> {
  const current = await loadManagedServers(host);
  const next = current.filter((s) => s.serverName !== serverName);
  await host.storage.set(SERVERS_INDEX_KEY, next);
  await host.storage.delete(`probe/${serverName}`);
  return next;
}

export async function diagnoseConnections(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  const findings: { code: string; messageKey: string }[] = [];
  if (!host.permissions.has('connections.manage')) {
    findings.push({
      code: 'missing_permission',
      messageKey: 'diag_missing_permission',
    });
    return findings;
  }
  const allowedHosts = parseAllowedHosts(host.settings.get('allowed-hosts'));
  const servers = await loadManagedServers(host);
  for (const server of servers) {
    if (server.enabled && !isHostAllowed(server.url, allowedHosts, false).ok) {
      findings.push({
        code: 'host_not_allowed',
        messageKey: 'error_host_not_allowed',
      });
    }
  }
  return findings;
}
