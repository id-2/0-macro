// Pure client model for `rox.github-agent` (B04): allowlist filtering, PR checks
// summary, diff line-range extraction, connection readiness, immediate revocation
// cache purge, and delete-data cleanup.

import type { Host, SettingValue } from '@rox-one/extension-sdk';

export interface GithubCheckRun {
  readonly name: string;
  readonly status: 'queued' | 'in_progress' | 'completed';
  readonly conclusion?:
    | 'success'
    | 'failure'
    | 'neutral'
    | 'cancelled'
    | 'skipped'
    | 'timed_out'
    | null;
  readonly htmlUrl?: string;
}

export interface GithubDiffFile {
  readonly path: string;
  readonly previousPath?: string;
  readonly kind: 'added' | 'modified' | 'deleted' | 'renamed';
  readonly additions: number;
  readonly deletions: number;
  readonly binary?: boolean;
  readonly patchOmitted?: boolean;
}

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
  readonly reviewDecision?:
    | 'approved'
    | 'changes_requested'
    | 'review_required'
    | 'pending';
  readonly headRef?: string;
  readonly baseRef?: string;
  readonly checks?: readonly GithubCheckRun[];
  readonly files?: readonly GithubDiffFile[];
  readonly patch?: string;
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

export interface ConnectionReadiness {
  readonly status:
    | 'ready'
    | 'missing_permissions'
    | 'missing_connection'
    | 'missing_repos';
  readonly missingPermissions: readonly string[];
  readonly missingConnection: boolean;
  readonly missingRepos: boolean;
}

export interface ChecksSummary {
  readonly total: number;
  readonly passed: number;
  readonly failed: number;
  readonly pending: number;
  readonly overall: 'passing' | 'failing' | 'pending' | 'none';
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

export function getMaxDiffLines(host: Host): number {
  const raw = host.settings.get<SettingValue>('max-diff-lines');
  if (typeof raw === 'number' && Number.isFinite(raw)) {
    return Math.min(500, Math.max(20, Math.floor(raw)));
  }
  return 200;
}

export function getConnectionReadiness(host: Host): ConnectionReadiness {
  const missingPermissions: string[] = [];
  if (!host.permissions.has('sessions.read')) {
    missingPermissions.push('sessions.read');
  }
  if (!host.permissions.has('sessions.start')) {
    missingPermissions.push('sessions.start');
  }
  const missingConnection =
    !host.permissions.has('connections.use') ||
    !host.permissions.has('network.connect');
  const missingRepos = getAllowedRepos(host).length === 0;

  if (missingPermissions.length > 0) {
    return {
      status: 'missing_permissions',
      missingPermissions,
      missingConnection,
      missingRepos,
    };
  }
  if (missingConnection) {
    return {
      status: 'missing_connection',
      missingPermissions,
      missingConnection,
      missingRepos,
    };
  }
  if (missingRepos) {
    return {
      status: 'missing_repos',
      missingPermissions,
      missingConnection,
      missingRepos,
    };
  }
  return {
    status: 'ready',
    missingPermissions,
    missingConnection,
    missingRepos,
  };
}

export function summarizeChecks(
  checks: readonly GithubCheckRun[] | undefined
): ChecksSummary {
  if (!checks || checks.length === 0) {
    return { total: 0, passed: 0, failed: 0, pending: 0, overall: 'none' };
  }
  let passed = 0;
  let failed = 0;
  let pending = 0;
  for (const run of checks) {
    if (run.status !== 'completed') {
      pending += 1;
      continue;
    }
    if (
      run.conclusion === 'failure' ||
      run.conclusion === 'timed_out' ||
      run.conclusion === 'cancelled'
    ) {
      failed += 1;
    } else if (
      run.conclusion === 'success' ||
      run.conclusion === 'neutral' ||
      run.conclusion === 'skipped'
    ) {
      passed += 1;
    } else {
      pending += 1;
    }
  }
  const overall = failed > 0 ? 'failing' : pending > 0 ? 'pending' : 'passing';
  return { total: checks.length, passed, failed, pending, overall };
}

export async function loadAllowedItems(
  host: Host,
  query = '',
  kind: 'all' | 'issue' | 'pr' = 'all'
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
      if (kind !== 'all' && item.kind !== kind) continue;
      if (
        q.length > 0 &&
        !item.title.toLowerCase().includes(q) &&
        !item.repo.toLowerCase().includes(q) &&
        !`#${item.number}`.includes(q)
      ) {
        continue;
      }
      items.push(item);
    }
  }
  return items;
}

function parseHunkNewStart(line: string): number | undefined {
  if (!line.startsWith('@@')) return undefined;
  const plusIdx = line.indexOf('+');
  if (plusIdx < 0) return undefined;
  const rest = line.slice(plusIdx + 1);
  const match = rest.match(/^[0-9]+/);
  if (!match) return undefined;
  return Number.parseInt(match[0], 10);
}

export function extractPatchSectionForFile(
  patch: string,
  filePath: string
): string | undefined {
  const lines = patch.split('\n');
  let active = false;
  let sawHeader = false;
  const collected: string[] = [];

  for (const line of lines) {
    if (line.startsWith('diff --git ')) {
      sawHeader = true;
      const targetSuffix = ` b/${filePath}`;
      active = line.endsWith(targetSuffix);
      if (active) collected.push(line);
      continue;
    }
    if (line.startsWith('+++ b/')) {
      if (!sawHeader) {
        active = line.slice('+++ b/'.length).trim() === filePath;
      }
      if (active) collected.push(line);
      continue;
    }
    if (active) {
      collected.push(line);
    }
  }

  if (collected.length > 0) return collected.join('\n');
  if (!sawHeader && patch.includes('@@')) return patch;
  return undefined;
}

export function extractLineRangeFromPatch(
  patch: string,
  filePath: string,
  startLine: number,
  endLine: number,
  maxLines = 200
): string | undefined {
  if (
    !Number.isInteger(startLine) ||
    !Number.isInteger(endLine) ||
    startLine < 1 ||
    endLine < startLine ||
    endLine - startLine + 1 > maxLines
  ) {
    return undefined;
  }
  const section = extractPatchSectionForFile(patch, filePath);
  if (!section) return undefined;

  let currentNewLine = 0;
  let inHunk = false;
  const selected: string[] = [];

  for (const line of section.split('\n')) {
    const newStart = parseHunkNewStart(line);
    if (newStart !== undefined) {
      currentNewLine = newStart;
      inHunk = true;
      continue;
    }
    if (!inHunk) continue;
    if (line.startsWith('-')) {
      if (currentNewLine >= startLine && currentNewLine <= endLine) {
        selected.push(line);
      }
    } else if (line.startsWith('+') || line.startsWith(' ')) {
      if (currentNewLine >= startLine && currentNewLine <= endLine) {
        selected.push(line);
      }
      currentNewLine += 1;
    }
  }

  return selected.length > 0 ? selected.join('\n') : undefined;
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

export async function attachDiffFragment(
  host: Host,
  item: CachedGithubItem,
  filePath: string,
  startLine: number,
  endLine: number
): Promise<{ key: string; context: string } | { errorKey: string }> {
  const allowed = new Set(getAllowedRepos(host));
  const norm = normalizeRepo(item.repo);
  if (!norm || !allowed.has(norm)) {
    return { errorKey: 'error_repository_not_allowed' };
  }
  if (!host.permissions.has('sessions.start')) {
    return { errorKey: 'error_permission_denied' };
  }
  const maxLines = getMaxDiffLines(host);
  const hunk = item.patch
    ? extractLineRangeFromPatch(
        item.patch,
        filePath,
        startLine,
        endLine,
        maxLines
      )
    : undefined;
  if (!hunk) {
    return { errorKey: 'ui_diff_invalid_range' };
  }
  const context = formatDiffContext(
    {
      repo: norm,
      number: item.number,
      title: item.title,
      state: item.state,
      filePath,
      startLine,
      endLine,
      hunk,
    },
    maxLines
  );
  const safePath = filePath.replace(/[^A-Za-z0-9_.-]/g, '_').slice(0, 80);
  const key = `attachments/${norm}/${item.number}/${safePath}-${startLine}-${endLine}`;
  await host.storage.set(key, {
    repo: norm,
    number: item.number,
    filePath,
    startLine,
    endLine,
    context,
    attachedAt: Date.now(),
  });
  return { key, context };
}

export async function revokeRepositoryCache(
  host: Host,
  repo: string
): Promise<number> {
  const norm = normalizeRepo(repo);
  if (!norm) return 0;
  let removed = 0;
  for (const prefix of [
    `items/${norm}`,
    `sync/${norm}`,
    `links/${norm}/`,
    `attachments/${norm}/`,
  ]) {
    const keys = await host.storage.list({ prefix });
    for (const key of keys) {
      if (key === prefix || key.startsWith(prefix)) {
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
