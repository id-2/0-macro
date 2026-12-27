// Data model and validation helpers for `rox.agent-annotations`.
import type { Host } from '@rox-one/extension-sdk';

export type AnnotationSeverity = 'info' | 'warning' | 'critical';
export type PinStatus = 'open' | 'resolved';

export interface ElementAnnotationPin {
  readonly id: string;
  readonly targetUrl: string;
  readonly selector: string;
  readonly comment: string;
  readonly severity: AnnotationSeverity;
  readonly tags: readonly string[];
  readonly status: PinStatus;
  readonly createdAt: string;
  readonly updatedAt: string;
}

export const PINS_STORAGE_KEY = 'pins/list';
export const SEVERITIES: readonly AnnotationSeverity[] = [
  'info',
  'warning',
  'critical',
];

function hasControlChars(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code < 0x20 || code === 0x7f) return true;
  }
  return false;
}

export function isSafePageUrl(raw: string): boolean {
  const trimmed = raw.trim();
  if (trimmed.length === 0 || trimmed.length > 2048) return false;
  if (hasControlChars(trimmed)) return false;
  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    return false;
  }
  if (parsed.username !== '' || parsed.password !== '') return false;
  if (parsed.protocol === 'https:') return parsed.hostname.length > 0;
  if (parsed.protocol === 'http:') {
    const host = parsed.hostname.toLowerCase();
    return host === 'localhost' || host === '127.0.0.1' || host === '[::1]';
  }
  return false;
}

export function isValidCssSelector(raw: string): boolean {
  const trimmed = raw.trim();
  if (trimmed.length === 0 || trimmed.length > 512) return false;
  if (hasControlChars(trimmed)) return false;
  const lower = trimmed.toLowerCase();
  if (
    lower.includes('<script') ||
    lower.includes('javascript:') ||
    lower.includes('expression(')
  ) {
    return false;
  }
  let parenDepth = 0;
  let bracketDepth = 0;
  let quote: '"' | "'" | null = null;
  let escaped = false;
  for (let i = 0; i < trimmed.length; i += 1) {
    const ch = trimmed[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (ch === '\\') {
      escaped = true;
      continue;
    }
    if (quote !== null) {
      if (ch === quote) quote = null;
      continue;
    }
    if (ch === '"' || ch === "'") {
      quote = ch;
    } else if (ch === '(') {
      parenDepth += 1;
    } else if (ch === ')') {
      parenDepth -= 1;
      if (parenDepth < 0) return false;
    } else if (ch === '[') {
      bracketDepth += 1;
    } else if (ch === ']') {
      bracketDepth -= 1;
      if (bracketDepth < 0) return false;
    }
  }
  return !escaped && quote === null && parenDepth === 0 && bracketDepth === 0;
}

export function normalizeTags(raw: string | readonly string[]): string[] {
  const parts = typeof raw === 'string' ? raw.split(',') : raw;
  const out: string[] = [];
  const seen = new Set<string>();
  for (const part of parts) {
    const tag = String(part).trim().toLowerCase();
    if (tag.length === 0 || tag.length > 48 || seen.has(tag)) continue;
    seen.add(tag);
    out.push(tag);
    if (out.length >= 12) break;
  }
  return out;
}

export function collectTags(items: readonly ElementAnnotationPin[]): string[] {
  const seen = new Set<string>();
  for (const item of items) {
    for (const tag of item.tags) seen.add(tag);
  }
  return Array.from(seen).sort();
}

export function filterPins(
  items: readonly ElementAnnotationPin[],
  severity: AnnotationSeverity | 'all',
  tag: string | 'all'
): ElementAnnotationPin[] {
  return items.filter((item) => {
    if (severity !== 'all' && item.severity !== severity) return false;
    if (tag !== 'all' && !item.tags.includes(tag)) return false;
    return true;
  });
}

export function countPinsForUrl(
  items: readonly ElementAnnotationPin[],
  targetUrl: string | undefined
): number {
  if (!targetUrl) return items.length;
  return items.filter((item) => item.targetUrl === targetUrl).length;
}

export function createPinRecord(input: {
  id?: string;
  targetUrl: string;
  selector: string;
  comment: string;
  severity: AnnotationSeverity;
  tags: string | readonly string[];
  now?: string;
}):
  | { ok: true; pin: ElementAnnotationPin }
  | {
      ok: false;
      errorKey:
        | 'ui_error_invalid_url'
        | 'ui_error_invalid_selector'
        | 'ui_error_empty_comment';
    } {
  if (!isSafePageUrl(input.targetUrl)) {
    return { ok: false, errorKey: 'ui_error_invalid_url' };
  }
  if (!isValidCssSelector(input.selector)) {
    return { ok: false, errorKey: 'ui_error_invalid_selector' };
  }
  const comment = input.comment.trim();
  if (comment.length === 0) {
    return { ok: false, errorKey: 'ui_error_empty_comment' };
  }
  const timestamp = input.now ?? new Date().toISOString();
  return {
    ok: true,
    pin: {
      id: input.id ?? `pin-${Date.now().toString(36)}`,
      targetUrl: input.targetUrl.trim(),
      selector: input.selector.trim(),
      comment,
      severity: input.severity,
      tags: normalizeTags(input.tags),
      status: 'open',
      createdAt: timestamp,
      updatedAt: timestamp,
    },
  };
}

export async function loadPins(host: Host): Promise<ElementAnnotationPin[]> {
  const stored =
    await host.storage.get<ElementAnnotationPin[]>(PINS_STORAGE_KEY);
  return Array.isArray(stored?.value) ? stored.value : [];
}

export async function savePins(
  host: Host,
  items: readonly ElementAnnotationPin[]
): Promise<void> {
  await host.storage.set(PINS_STORAGE_KEY, items);
}
