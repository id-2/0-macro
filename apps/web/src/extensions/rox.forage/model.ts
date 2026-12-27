// Data model and strict HTTPS helpers for `rox.forage`.

import type { Host } from '@rox-one/extension-sdk';

export type CrawlStatus = 'running' | 'completed' | 'cancelled';

export interface ForageSnapshot {
  readonly id: string;
  readonly title: string;
  readonly url: string;
  readonly contentHash: string;
  readonly capturedAt: string;
  readonly lines: readonly string[];
}

export interface ForageCrawlJob {
  readonly id: string;
  readonly scope: string;
  readonly status: CrawlStatus;
  readonly pagesDone: number;
  readonly maxPages: number;
}

export interface ForageDiffData {
  readonly path: string;
  readonly patch: string;
  readonly additions: number;
  readonly deletions: number;
}

export const FORAGE_STORAGE_KEY = 'forage/snapshots';

export const DEFAULT_SNAPSHOTS: readonly ForageSnapshot[] = [
  {
    id: 'snap-101',
    title: 'Web Fetch Specification',
    url: 'https://developer.mozilla.org/en-US/docs/Web/API/Fetch_API',
    contentHash: '9f86d081884c',
    capturedAt: '2026-12-21T08:30:00Z',
    lines: [
      'Fetch returns a Promise resolving to a Response.',
      'CORS restricts cross-origin reads unless allowed.',
      'AbortSignal cancels pending network requests.',
    ],
  },
  {
    id: 'snap-102',
    title: 'Web Fetch Specification (refresh)',
    url: 'https://developer.mozilla.org/en-US/docs/Web/API/Fetch_API',
    contentHash: '4e07408562be',
    capturedAt: '2026-12-21T09:15:00Z',
    lines: [
      'Fetch returns a Promise resolving to a Response.',
      'CORS restricts cross-origin reads unless explicitly allowed.',
      'AbortSignal and AbortSignal.timeout cancel pending requests.',
    ],
  },
];

export const DEFAULT_CRAWLS: readonly ForageCrawlJob[] = [
  {
    id: 'crawl-1',
    scope: 'docs.rs/serde',
    status: 'completed',
    pagesDone: 12,
    maxPages: 12,
  },
  {
    id: 'crawl-2',
    scope: 'developer.mozilla.org/en-US/docs/Web/API',
    status: 'running',
    pagesDone: 4,
    maxPages: 10,
  },
];

export function isSafeHttpsUrl(raw: string): boolean {
  if (!raw || raw.length > 2048) return false;
  if (/[\s<>"'\\`]/.test(raw)) return false;
  for (let i = 0; i < raw.length; i += 1) {
    const code = raw.charCodeAt(i);
    if (code <= 0x1f || code === 0x7f) return false;
  }
  if (!/^https:\/\//i.test(raw)) return false;
  const authority = raw.slice(8).split(/[/?#]/, 1)[0] ?? '';
  return authority.length > 0 && !authority.includes('@');
}

export function buildSnapshotDiff(
  before: ForageSnapshot,
  after: ForageSnapshot
): ForageDiffData {
  const maxLen = Math.max(before.lines.length, after.lines.length);
  const body: string[] = [];
  let additions = 0;
  let deletions = 0;
  for (let i = 0; i < maxLen; i += 1) {
    const oldLine = before.lines[i];
    const newLine = after.lines[i];
    if (oldLine === newLine && oldLine !== undefined) {
      body.push(` ${oldLine}`);
    } else {
      if (oldLine !== undefined) {
        body.push(`-${oldLine}`);
        deletions += 1;
      }
      if (newLine !== undefined) {
        body.push(`+${newLine}`);
        additions += 1;
      }
    }
  }
  const path = `${before.id}..${after.id}.txt`;
  const patch = [
    `--- a/${before.id}.txt`,
    `+++ b/${after.id}.txt`,
    `@@ -1,${before.lines.length} +1,${after.lines.length} @@`,
    ...body,
  ].join('\n');
  return { path, patch, additions, deletions };
}

export async function loadSnapshots(host: Host): Promise<ForageSnapshot[]> {
  const stored = await host.storage.get<ForageSnapshot[]>(FORAGE_STORAGE_KEY);
  return stored?.value && Array.isArray(stored.value)
    ? stored.value
    : [...DEFAULT_SNAPSHOTS];
}
