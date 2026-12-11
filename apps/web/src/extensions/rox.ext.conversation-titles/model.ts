// Web model for `rox.ext.conversation-titles` (D20):
// - Ported prompt/framing and output parsing (MIT DeepSeek, rev da0d9842)
// - Manual title preservation (explicit pin + out-of-band edit detection -> 0 model calls)
// - `model.call` + `sessions.rename` (via host adapter)
// - Clean `deleteExtensionData`

import type { Host } from '@macro-inc/extension-sdk';
import { publishRefresh } from './refresh';

export const META_PREFIX = 'title-meta/';
export const SEEN_PREFIX = 'seen/';

export type TitleSource = 'generated' | 'user';

export interface TitleMeta {
  readonly sessionId: string;
  readonly source: TitleSource;
  readonly lastGeneratedTitle?: string;
  readonly updatedAt: string;
}

export interface UserPrompt {
  readonly seq: number;
  readonly text: string;
}

export interface TitleRefreshRequest {
  readonly sessionId: string;
  readonly currentTitle: string;
  readonly titleIsGenerated: boolean;
  readonly prompts: readonly UserPrompt[];
  readonly explicitRefresh?: boolean;
  readonly rename: (sessionId: string, nextTitle: string) => Promise<void>;
}

export type TitleRefreshOutcome =
  | {
      readonly status: 'renamed';
      readonly previous: string;
      readonly title: string;
    }
  | { readonly status: 'unchanged'; readonly title: string }
  | { readonly status: 'skipped-manual'; readonly title: string };

export class TitleRefusalError extends Error {
  constructor(
    readonly reason: 'title_pinned' | 'input_too_large' | 'empty_title',
    message: string
  ) {
    super(message);
    this.name = 'TitleRefusalError';
  }
}

const EMPHASIS_WRAPPER = /^(?<marker>\*{1,3})(?<inner>\S(?:.*\S)?)\k<marker>$/u;

/** Ported from DeepSeek Harness `session-title-all-prompts-llm/src/index.ts:118-124` (MIT). */
export function titleFromOutput(text: string): string {
  const line =
    text
      .split(/\r?\n/u)
      .map((item) => item.trim())
      .find((item) => item.length > 0) ?? '';
  const groups = EMPHASIS_WRAPPER.exec(line)?.groups;
  const marker = groups?.['marker'];
  const inner = groups?.['inner'];
  const unwrapped =
    marker === undefined || inner === undefined || inner.includes(marker)
      ? line
      : inner;
  return unwrapped
    .replace(/[\p{Cc}]+/gu, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

/** Ported from DeepSeek Harness `session-title-all-prompts-llm/src/index.ts:100-105` (MIT). */
export function frameMessages(
  messages: readonly UserPrompt[],
  currentTitle?: string
): string {
  if (currentTitle !== undefined && currentTitle.trim().length > 0) {
    return `Update the session title from this JSON object:\n${JSON.stringify({ currentTitle, messages })}`;
  }
  return `Generate the session title from this JSON array of human messages:\n${JSON.stringify(messages)}`;
}

const metaKey = (sessionId: string) => `${META_PREFIX}${sessionId}`;

export async function getTitleMeta(
  host: Host,
  sessionId: string
): Promise<TitleMeta | undefined> {
  const entry = await host.storage.get<TitleMeta>(metaKey(sessionId));
  return entry?.value;
}

export async function seedGeneratedTitle(
  host: Host,
  sessionId: string,
  title: string
): Promise<TitleMeta> {
  const meta: TitleMeta = {
    sessionId,
    source: 'generated',
    lastGeneratedTitle: title,
    updatedAt: new Date().toISOString(),
  };
  await host.storage.set(metaKey(sessionId), meta);
  return meta;
}

export async function pinTitle(
  host: Host,
  sessionId: string
): Promise<TitleMeta> {
  const meta: TitleMeta = {
    sessionId,
    source: 'user',
    updatedAt: new Date().toISOString(),
  };
  await host.storage.set(metaKey(sessionId), meta);
  publishRefresh(sessionId);
  return meta;
}

export function isManualTitle(
  currentTitle: string,
  titleIsGenerated: boolean,
  meta: TitleMeta | undefined
): boolean {
  if (!titleIsGenerated) return true;
  if (meta?.source === 'user') return true;
  if (
    meta?.lastGeneratedTitle !== undefined &&
    meta.lastGeneratedTitle !== currentTitle
  )
    return true;
  return false;
}

/**
 * Refreshes a conversation's title via `host.data.model.complete` (`model.call`) +
 * `rename` (`sessions.rename`), strictly preserving manually edited titles (0 model calls).
 */
export async function refreshConversationTitle(
  host: Host,
  req: TitleRefreshRequest
): Promise<TitleRefreshOutcome> {
  const meta = await getTitleMeta(host, req.sessionId);
  if (isManualTitle(req.currentTitle, req.titleIsGenerated, meta)) {
    if (meta?.source !== 'user') await pinTitle(host, req.sessionId);
    if (req.explicitRefresh) {
      throw new TitleRefusalError(
        'title_pinned',
        'This title was set manually and is never overwritten.'
      );
    }
    return { status: 'skipped-manual', title: req.currentTitle };
  }

  const maxInputBytes = host.settings.get<number>('max-input-bytes') ?? 4096;
  const framed = frameMessages(req.prompts, req.currentTitle);
  if (new TextEncoder().encode(framed).length > maxInputBytes) {
    throw new TitleRefusalError(
      'input_too_large',
      'Prompt input exceeds max-input-bytes'
    );
  }

  const targetWords = host.settings.get<number>('target-words') ?? 5;
  const targetCjk = host.settings.get<number>('target-cjk-characters') ?? 10;
  const prompt = [
    `Aim for about ${targetWords} words or ${targetCjk} CJK characters. Return only the title on one line.`,
    'Keep currentTitle unchanged unless the topic materially changed.',
    framed,
  ].join('\n');

  const response = await host.data.model.complete({
    sessionId: req.sessionId,
    prompt,
    maxResponseBytes: 512,
  });
  const nextTitle = titleFromOutput(response.text);
  if (nextTitle.length === 0) {
    throw new TitleRefusalError('empty_title', 'Model produced an empty title');
  }

  if (nextTitle === req.currentTitle) {
    await seedGeneratedTitle(host, req.sessionId, req.currentTitle);
    return { status: 'unchanged', title: req.currentTitle };
  }

  await req.rename(req.sessionId, nextTitle);
  await seedGeneratedTitle(host, req.sessionId, nextTitle);
  publishRefresh(req.sessionId);
  return { status: 'renamed', previous: req.currentTitle, title: nextTitle };
}

/** Removes all package storage keys on delete-data; existing conversation titles stay intact. */
export async function deleteExtensionData(host: Host): Promise<number> {
  let removed = 0;
  for (const prefix of [META_PREFIX, SEEN_PREFIX]) {
    const keys = await host.storage.list({ prefix, limit: 1000 });
    for (const key of keys) {
      await host.storage.delete(key);
      removed += 1;
    }
  }
  return removed;
}
