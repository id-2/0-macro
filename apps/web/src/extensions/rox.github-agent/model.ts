// Pure client model for `rox.github-agent` (B04): allowlist filtering, diff
// fragment formatting, immediate revocation cache purge, and delete-data cleanup.

import type { Host, SettingValue } from '@macro-inc/extension-sdk';

export interface CachedGithubItem {
  readonly repo: string;
  readonly kind: 'issue' | 'pr';
  readonly number: number;
  readonly title: string;
  readonly state: string;
  readonly labels: readonly string[];
  readonly htmlUrl: string;
  readonly updatedAt: string;
  readonly syncedAt: number;
}

export interface DiffSelection {
  readonly repo: string;
  readonly number: number;
  readonly title: string;
  readonly state: string;
  readonly filePath: string;
  readonly startLine: number;
  readonly endLine: number;
  readonly hunk: string;
}

export function normalizeRepo(repo: string): string | undefined {
  const trimmed = repo.trim().toLowerCase();
  const parts = trimmed.split('/');
  if (parts.length !== 2 || !parts[0] || !parts[1]) return undefined;
  return `${parts[0]}/${parts[1]}`;
}

export function getAllowedRepos(host: Host): string[] {
  const raw = host.settings.get<SettingValue>('allowed-repos');
  if (!Array.isArray(raw)) return [];
  const seen = new Set<string>();
  const out: string[] = [];
  for (const entry of raw) {
    if (typeof entry !== 'string') continue;
    const norm = normalizeRepo(entry);
    if (norm && !seen.has(norm)) {
      seen.add(norm);
      out.push(norm);
    }
  }
  return out;
}

export async function loadAllowedItems(
  host: Host,
  query = ''
): Promise<CachedGithubItem[]> {
  const allowed = new Set(getAllowedRepos(host));
  if (allowed.size === 0) return [];
  const keys = await host.storage.list({ prefix: 'items/' });
  const q = query.trim().toLowerCase();
  const items: CachedGithubItem[] = [];
  for (const key of keys) {
    const repo = key.slice('items/'.length);
    if (!allowed.has(repo)) continue;
    const stored = await host.storage.get<CachedGithubItem[]>(key);
    if (!stored || !Array.isArray(stored.value)) continue;
    for (const item of stored.value) {
      if (
        q.length > 0 &&
        !item.title.toLowerCase().includes(q) &&
        !item.repo.toLowerCase().includes(q)
      ) {
        continue;
      }
      items.push(item);
    }
  }
  return items;
}

export function formatDiffContext(
  selection: DiffSelection,
  maxLines = 200
): string {
  const lines = selection.hunk.split('\n').slice(0, maxLines).join('\n');
  return [
    `GitHub PR ${selection.repo}#${selection.number}: ${selection.title}`,
    `State: ${selection.state}`,
    `Selected diff fragment: ${selection.filePath}:${selection.startLine}-${selection.endLine}`,
    '```diff',
    lines,
    '```',
  ].join('\n');
}

export async function revokeRepositoryCache(
  host: Host,
  repo: string
): Promise<number> {
  const norm = normalizeRepo(repo);
  if (!norm) return 0;
  let removed = 0;
  for (const prefix of [`items/${norm}`, `sync/${norm}`, `links/${norm}/`]) {
    const keys = await host.storage.list({ prefix });
    for (const key of keys) {
      if (key === prefix || key.startsWith(`${prefix}`)) {
        await host.storage.delete(key);
        removed += 1;
      }
    }
  }
  return removed;
}

export async function deleteAllGithubData(host: Host): Promise<number> {
  const keys = await host.storage.list();
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
