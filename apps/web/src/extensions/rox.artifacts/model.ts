// Artifact gallery model and strict https-only link validation for `rox.artifacts`.

import type { Host } from '@rox-one/extension-sdk';

export const ARTIFACTS_STORAGE_KEY = 'artifacts.gallery.v1';

export type ArtifactKind = 'report' | 'deck' | 'spec' | 'bundle';

export interface PublishedArtifact {
  readonly id: string;
  readonly title: string;
  readonly kind: ArtifactKind;
  readonly version: string;
  readonly url: string;
  readonly scopeId: string;
  readonly publishedAtMs: number;
}

export function validateHttpsArtifactUrl(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  try {
    const parsed = new URL(trimmed);
    if (parsed.protocol !== 'https:') return null;
    if (!parsed.hostname) return null;
    return parsed.toString();
  } catch {
    return null;
  }
}

export function registerArtifact(
  items: readonly PublishedArtifact[],
  input: {
    readonly title: string;
    readonly kind: ArtifactKind;
    readonly version: string;
    readonly url: string;
    readonly scopeId: string;
  },
  nowMs: number
):
  | {
      readonly ok: true;
      readonly items: PublishedArtifact[];
      readonly item: PublishedArtifact;
    }
  | { readonly ok: false; readonly reasonKey: string } {
  const title = input.title.trim();
  if (!title) return { ok: false, reasonKey: 'error_empty_title' };
  const safeUrl = validateHttpsArtifactUrl(input.url);
  if (!safeUrl) return { ok: false, reasonKey: 'error_https_only' };
  const version = input.version.trim() || 'v1';
  const item: PublishedArtifact = {
    id: `art-${nowMs}-${items.length}`,
    title: title.slice(0, 120),
    kind: input.kind,
    version: version.slice(0, 32),
    url: safeUrl,
    scopeId: input.scopeId.trim() || 'default',
    publishedAtMs: nowMs,
  };
  return { ok: true, items: [item, ...items], item };
}

export function filterArtifacts(
  items: readonly PublishedArtifact[],
  query: string,
  kind: ArtifactKind | 'all'
): PublishedArtifact[] {
  const normalized = query.trim().toLowerCase();
  return items.filter((item) => {
    if (kind !== 'all' && item.kind !== kind) return false;
    if (!normalized) return true;
    return `${item.title} ${item.version} ${item.kind} ${item.url}`
      .toLowerCase()
      .includes(normalized);
  });
}

function isArtifact(value: unknown): value is PublishedArtifact {
  if (typeof value !== 'object' || value === null) return false;
  const row = value as Record<string, unknown>;
  return (
    typeof row.id === 'string' &&
    typeof row.title === 'string' &&
    (row.kind === 'report' ||
      row.kind === 'deck' ||
      row.kind === 'spec' ||
      row.kind === 'bundle') &&
    typeof row.version === 'string' &&
    typeof row.url === 'string' &&
    typeof row.scopeId === 'string' &&
    typeof row.publishedAtMs === 'number'
  );
}

export async function loadArtifacts(host: Host): Promise<PublishedArtifact[]> {
  try {
    const stored = await host.storage.get<unknown>(ARTIFACTS_STORAGE_KEY);
    if (!stored || !Array.isArray(stored.value)) return [];
    return stored.value.filter(isArtifact);
  } catch {
    return [];
  }
}

export async function saveArtifacts(
  host: Host,
  items: readonly PublishedArtifact[]
): Promise<void> {
  await host.storage.set(ARTIFACTS_STORAGE_KEY, [...items]);
}
