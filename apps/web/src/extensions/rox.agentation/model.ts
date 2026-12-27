// Data model and storage helpers for `rox.agentation`.
import type { Host } from '@rox-one/extension-sdk';

export type AnnotationStatus =
  | 'pending'
  | 'acknowledged'
  | 'resolved'
  | 'dismissed';

export type ReplyAuthor = 'agent' | 'user';

export interface AnnotationReply {
  readonly id: string;
  readonly author: ReplyAuthor;
  readonly body: string;
  readonly createdAt: string;
}

export interface UiAnnotation {
  readonly id: string;
  readonly route: string;
  readonly selector: string;
  readonly componentPath: string;
  readonly comment: string;
  readonly status: AnnotationStatus;
  readonly createdAt: string;
  readonly updatedAt: string;
  readonly replies: readonly AnnotationReply[];
}

export const ANNOTATIONS_KEY = 'annotations/list';
export const WATCH_MODE_KEY = 'settings/watch-mode';
export const ANNOTATION_STATUSES: readonly AnnotationStatus[] = [
  'pending',
  'acknowledged',
  'resolved',
  'dismissed',
];

function hasControlChars(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code < 0x20 || code === 0x7f) return true;
  }
  return false;
}

export function isSafeRoute(raw: string): boolean {
  const trimmed = raw.trim();
  if (trimmed.length === 0 || trimmed.length > 256) return false;
  if (hasControlChars(trimmed)) return false;
  if (!trimmed.startsWith('/')) return false;
  if (trimmed.startsWith('//')) return false;
  const lower = trimmed.toLowerCase();
  if (lower.includes('javascript:') || lower.includes('data:')) return false;
  return true;
}

export function isSafeSelector(raw: string): boolean {
  const trimmed = raw.trim();
  if (trimmed.length === 0 || trimmed.length > 512) return false;
  if (hasControlChars(trimmed)) return false;
  const lower = trimmed.toLowerCase();
  if (lower.includes('<script') || lower.includes('javascript:')) return false;
  return true;
}

export function isSafeComponentPath(raw: string): boolean {
  const trimmed = raw.trim();
  if (trimmed.length === 0 || trimmed.length > 256) return false;
  if (hasControlChars(trimmed)) return false;
  if (trimmed.includes('..')) return false;
  return true;
}

export function countPending(items: readonly UiAnnotation[]): number {
  let count = 0;
  for (const item of items) {
    if (item.status === 'pending') count += 1;
  }
  return count;
}

export function filterByStatus(
  items: readonly UiAnnotation[],
  status: AnnotationStatus | 'all'
): UiAnnotation[] {
  if (status === 'all') return [...items];
  return items.filter((item) => item.status === status);
}

export async function loadAnnotations(host: Host): Promise<UiAnnotation[]> {
  const stored = await host.storage.get<UiAnnotation[]>(ANNOTATIONS_KEY);
  return Array.isArray(stored?.value) ? stored.value : [];
}

export async function saveAnnotations(
  host: Host,
  items: readonly UiAnnotation[]
): Promise<void> {
  await host.storage.set(ANNOTATIONS_KEY, items);
}

export async function loadWatchMode(host: Host): Promise<boolean> {
  const stored = await host.storage.get<boolean>(WATCH_MODE_KEY);
  if (typeof stored?.value === 'boolean') return stored.value;
  return Boolean(host.settings.get('watch-mode'));
}

export async function saveWatchMode(
  host: Host,
  enabled: boolean
): Promise<void> {
  await host.storage.set(WATCH_MODE_KEY, enabled);
}

export function createAnnotationRecord(input: {
  id?: string;
  route: string;
  selector: string;
  componentPath: string;
  comment: string;
  now?: string;
}):
  | { ok: true; item: UiAnnotation }
  | {
      ok: false;
      errorKey:
        | 'ui_error_invalid_route'
        | 'ui_error_invalid_selector'
        | 'ui_error_invalid_component'
        | 'ui_error_empty_comment';
    } {
  if (!isSafeRoute(input.route)) {
    return { ok: false, errorKey: 'ui_error_invalid_route' };
  }
  if (!isSafeSelector(input.selector)) {
    return { ok: false, errorKey: 'ui_error_invalid_selector' };
  }
  if (!isSafeComponentPath(input.componentPath)) {
    return { ok: false, errorKey: 'ui_error_invalid_component' };
  }
  const comment = input.comment.trim();
  if (comment.length === 0) {
    return { ok: false, errorKey: 'ui_error_empty_comment' };
  }
  const timestamp = input.now ?? new Date().toISOString();
  const id = input.id ?? `ann-${Date.now().toString(36)}`;
  return {
    ok: true,
    item: {
      id,
      route: input.route.trim(),
      selector: input.selector.trim(),
      componentPath: input.componentPath.trim(),
      comment,
      status: 'pending',
      createdAt: timestamp,
      updatedAt: timestamp,
      replies: [],
    },
  };
}

export function transitionAnnotationStatus(
  items: readonly UiAnnotation[],
  annotationId: string,
  status: AnnotationStatus,
  now?: string
): UiAnnotation[] {
  const timestamp = now ?? new Date().toISOString();
  return items.map((item) =>
    item.id === annotationId ? { ...item, status, updatedAt: timestamp } : item
  );
}

export function appendAnnotationReply(
  items: readonly UiAnnotation[],
  annotationId: string,
  body: string,
  author: ReplyAuthor,
  now?: string
): UiAnnotation[] {
  const text = body.trim();
  if (text.length === 0) return [...items];
  const timestamp = now ?? new Date().toISOString();
  return items.map((item) => {
    if (item.id !== annotationId) return item;
    const reply: AnnotationReply = {
      id: `rep-${item.replies.length + 1}-${Date.now().toString(36)}`,
      author,
      body: text,
      createdAt: timestamp,
    };
    return {
      ...item,
      updatedAt: timestamp,
      replies: [...item.replies, reply],
    };
  });
}
