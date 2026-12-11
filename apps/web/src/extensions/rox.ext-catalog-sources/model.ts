// Client-side model for `rox.ext-catalog-sources` (D16).
import type { Host } from '@macro-inc/extension-sdk';

export interface CatalogSourceConfig {
  readonly url: string;
  readonly publicKeyBase64: string;
  readonly title?: string;
}

export interface CuratorDraft {
  readonly draftId: string;
  readonly status: 'draft';
  readonly packageId: string;
  readonly version: string;
  readonly title: string;
  readonly sourceUrl: string;
  readonly contentSha256: string;
  readonly signingKeyId: string;
}

export function isValidHttpsSourceUrl(raw: string): boolean {
  const trimmed = raw.trim();
  if (!trimmed.startsWith('https://') || trimmed.includes('#')) return false;
  const rest = trimmed.slice('https://'.length);
  const authority = rest.split('/')[0] ?? '';
  return authority.length > 0 && !authority.includes('@');
}

export async function loadCuratorDrafts(host: Host): Promise<CuratorDraft[]> {
  const keys = await host.storage.list({ prefix: 'drafts/' });
  const drafts: CuratorDraft[] = [];
  for (const key of keys) {
    const stored = await host.storage.get<CuratorDraft>(key);
    if (stored && stored.value.status === 'draft') {
      drafts.push(stored.value);
    }
  }
  return drafts;
}

export async function deleteCatalogSourcesData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'sources/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
