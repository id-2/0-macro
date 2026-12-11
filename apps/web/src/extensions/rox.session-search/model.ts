// Client-side search model, ACL-filtered suggestion builder, jump locator, and data cleanup
// for `rox.session-search` (D02).

import type { Host, SessionSnapshot } from '@macro-inc/extension-sdk';
import { getCachedSuggestions, setCachedSuggestions } from './refresh';

export type SearchScope = 'same-project' | 'all-accessible';

export interface SearchableMessage {
  readonly sessionId: string;
  readonly sessionTitle: string;
  readonly projectId?: string;
  readonly messageId: string;
  readonly seq: number;
  readonly text: string;
}

export interface GotoTarget {
  readonly sessionId: string;
  readonly messageId: string;
  readonly seq: number;
}

export interface SearchHit {
  readonly sessionId: string;
  readonly sessionTitle: string;
  readonly messageId: string;
  readonly snippet: string;
  readonly goto: GotoTarget;
}

export interface SearchOutcome {
  readonly query: string;
  readonly hits: readonly SearchHit[];
  readonly capped: boolean;
}

export const RECENT_PREFIX = 'recent/';
export const PREFS_PREFIX = 'prefs/';

/**
 * Loads only sessions the host returns from `host.data.sessions.list` (already
 * ACL-filtered by the host for the calling user). Never enumerates foreign ids.
 */
export async function loadAccessibleSessions(
  host: Host
): Promise<readonly SessionSnapshot[]> {
  return host.data.sessions.list({ limit: 100 });
}

/**
 * Filters candidate message snapshots strictly to sessions present in the host's
 * accessible allowlist, then matches phrase and returns goto targets.
 */
export function searchAccessibleMessages(
  accessibleIds: ReadonlySet<string>,
  messages: readonly SearchableMessage[],
  queryRaw: string,
  options: {
    maxResults?: number;
    excludeSessionId?: string;
    projectId?: string;
    scope?: SearchScope;
  } = {}
): SearchOutcome {
  const query = queryRaw.trim();
  if (query.length === 0) return { query: '', hits: [], capped: false };
  const needle = query.toLowerCase();
  const cap = Math.max(1, Math.min(100, options.maxResults ?? 50));
  const scope = options.scope ?? 'same-project';

  const hits: SearchHit[] = [];
  let capped = false;

  for (const msg of messages) {
    if (!accessibleIds.has(msg.sessionId)) continue;
    if (options.excludeSessionId && msg.sessionId === options.excludeSessionId)
      continue;
    if (
      scope === 'same-project' &&
      options.projectId &&
      msg.projectId !== options.projectId
    )
      continue;
    if (!msg.text.toLowerCase().includes(needle)) continue;

    if (hits.length >= cap) {
      capped = true;
      break;
    }
    hits.push({
      sessionId: msg.sessionId,
      sessionTitle: msg.sessionTitle,
      messageId: msg.messageId,
      snippet:
        msg.text.length > 200 ? `${msg.text.slice(0, 197)}...` : msg.text,
      goto: {
        sessionId: msg.sessionId,
        messageId: msg.messageId,
        seq: msg.seq,
      },
    });
  }

  return { query, hits, capped };
}

/**
 * Builds autocomplete suggestions strictly from messages whose sessionId is in
 * `accessibleIds`. Matches from foreign sessions are absent even in suggestions.
 */
export function buildSuggestions(
  accessibleIds: ReadonlySet<string>,
  messages: readonly SearchableMessage[],
  prefixRaw: string,
  limit = 10
): readonly string[] {
  const prefix = prefixRaw.trim().toLowerCase();
  if (prefix.length === 0) return [];
  const cacheKey = `${[...accessibleIds].sort().join(',')}:${prefix}`;
  const cached = getCachedSuggestions(cacheKey);
  if (cached !== undefined) return cached;

  const seen = new Set<string>();
  const out: string[] = [];
  for (const msg of messages) {
    if (!accessibleIds.has(msg.sessionId)) continue;
    for (const token of msg.text.split(/[^A-Za-z0-9_-]+/)) {
      if (token.length === 0) continue;
      const lower = token.toLowerCase();
      if (lower.startsWith(prefix) && !seen.has(lower)) {
        seen.add(lower);
        out.push(token);
        if (out.length >= limit) {
          setCachedSuggestions(cacheKey, out);
          return out;
        }
      }
    }
  }
  setCachedSuggestions(cacheKey, out);
  return out;
}

export async function recordRecentQuery(
  host: Host,
  query: string,
  hitCount: number
): Promise<void> {
  const slug = query
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '')
    .slice(0, 40);
  const key = `${RECENT_PREFIX}${slug || 'q'}`;
  await host.storage.set(key, { query: query.trim(), hitCount });
}

export async function listRecentQueries(
  host: Host
): Promise<readonly string[]> {
  const keys = await host.storage.list({ prefix: RECENT_PREFIX, limit: 20 });
  const results: string[] = [];
  for (const key of keys) {
    const entry = await host.storage.get<{ query?: string }>(key);
    if (typeof entry?.value?.query === 'string')
      results.push(entry.value.query);
  }
  return results;
}

/** Removes all package storage keys on delete-data without affecting Rox sessions. */
export async function deleteExtensionData(host: Host): Promise<number> {
  let removed = 0;
  for (const prefix of [RECENT_PREFIX, PREFS_PREFIX]) {
    const keys = await host.storage.list({ prefix, limit: 500 });
    for (const key of keys) {
      await host.storage.delete(key);
      removed += 1;
    }
  }
  return removed;
}
