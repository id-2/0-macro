// Model helpers for `rox.ext.notion` (D18). Never caches page or block content.

import type { Host } from '@macro-inc/extension-sdk';

export const ATTACHED_PAGES_KEY = 'attached/pages';

export interface AttachedPageMeta {
  readonly pageId: string;
  readonly title: string;
  readonly lastEditedTime?: string;
  readonly url?: string;
  readonly addedAtMs: number;
}

export interface NotionBlockCardData {
  readonly pageId: string;
  readonly pageTitle: string;
  readonly blockId: string;
  readonly text: string;
  readonly lastEditedTime?: string;
  readonly url?: string;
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

export async function loadAttachedPages(
  host: Host
): Promise<AttachedPageMeta[]> {
  const stored = await host.storage.get<AttachedPageMeta[]>(ATTACHED_PAGES_KEY);
  return Array.isArray(stored?.value) ? stored.value : [];
}

export async function removeAttachedPage(
  host: Host,
  pageId: string
): Promise<AttachedPageMeta[]> {
  const pages = await loadAttachedPages(host);
  const next = pages.filter((p) => p.pageId !== pageId);
  await host.storage.set(ATTACHED_PAGES_KEY, next);
  return next;
}

export function extractBlockCard(
  result: unknown
): NotionBlockCardData | undefined {
  if (typeof result !== 'object' || result === null) return undefined;
  const container =
    'data' in result ? (result as { data?: unknown }).data : result;
  if (typeof container !== 'object' || container === null) return undefined;
  const obj = container as Record<string, unknown>;
  if (
    typeof obj.pageId !== 'string' ||
    typeof obj.pageTitle !== 'string' ||
    typeof obj.text !== 'string'
  ) {
    return undefined;
  }
  return {
    pageId: obj.pageId,
    pageTitle: obj.pageTitle,
    blockId: typeof obj.blockId === 'string' ? obj.blockId : '',
    text: obj.text,
    lastEditedTime:
      typeof obj.lastEditedTime === 'string' ? obj.lastEditedTime : undefined,
    url: safeHttpsUrl(obj.url),
  };
}

export async function diagnoseNotion(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  if (!host.permissions.has('connections.use')) {
    return [{ code: 'consent_revoked', messageKey: 'error_consent_revoked' }];
  }
  return [];
}
