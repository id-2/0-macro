// Domain model and storage helpers for `rox.doc-review`.

import type { Host } from '@rox-one/extension-sdk';

export const DOC_FORMATS = [
  'md',
  'pdf',
  'docx',
  'pptx',
  'xlsx',
  'html',
] as const;

export type DocumentFormat = (typeof DOC_FORMATS)[number];
export type CommentStatus = 'open' | 'resolved';
export type CommentFilter = CommentStatus | 'all';
export type ExportFormat = 'markdown' | 'json';

export type ReviewAnchor =
  | {
      readonly kind: 'line';
      readonly lineStart: number;
      readonly lineEnd?: number;
    }
  | { readonly kind: 'page'; readonly page: number; readonly excerpt?: string }
  | {
      readonly kind: 'slide';
      readonly slide: number;
      readonly excerpt?: string;
    }
  | { readonly kind: 'sheet'; readonly sheet: string; readonly cell: string }
  | { readonly kind: 'selector'; readonly selector: string };

export interface ReviewReply {
  readonly id: string;
  readonly authorId: string;
  readonly body: string;
  readonly createdAt: string;
}

export interface ReviewComment {
  readonly id: string;
  readonly documentId: string;
  readonly format: DocumentFormat;
  readonly anchor: ReviewAnchor;
  readonly authorId: string;
  readonly body: string;
  readonly status: CommentStatus;
  readonly revision: number;
  readonly createdAt: string;
  readonly updatedAt: string;
  readonly resolvedBy?: string;
  readonly replies: readonly ReviewReply[];
}

export interface ReviewThread {
  readonly documentId: string;
  readonly format: DocumentFormat;
  readonly revision: number;
  readonly comments: readonly ReviewComment[];
}

export type DocReviewErrorCode =
  | 'invalid_document_id'
  | 'invalid_comment'
  | 'invalid_anchor'
  | 'comment_not_found'
  | 'revision_conflict'
  | 'bundle_too_large'
  | 'bundle_malformed'
  | 'bundle_unsafe_path';

export class DocReviewError extends Error {
  constructor(
    readonly code: DocReviewErrorCode,
    message: string
  ) {
    super(message);
    this.name = 'DocReviewError';
  }
}

export const MAX_COMMENT_BODY_BYTES = 8192;
export const MAX_IMPORT_COMMENTS = 200;
export const DEFAULT_MAX_IMPORT_BYTES = 131072;

const SAFE_ID_PATTERN = /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/;
const CELL_REF_PATTERN = /^[A-Za-z]{1,4}[1-9][0-9]{0,5}$/;
const SCHEME_PATTERN = /^[A-Za-z][A-Za-z0-9+.-]*:/;

function hasControlChar(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code < 0x20 || code === 0x7f) return true;
  }
  return false;
}

export function utf8ByteLength(value: string): number {
  return new TextEncoder().encode(value).length;
}

export function isSafeDocumentId(documentId: string): boolean {
  if (!documentId || hasControlChar(documentId)) return false;
  if (
    documentId.includes('..') ||
    documentId.includes('/') ||
    documentId.includes('\\')
  ) {
    return false;
  }
  return SAFE_ID_PATTERN.test(documentId);
}

export function isSafeImportPath(sourcePath: string): boolean {
  const trimmed = sourcePath.trim();
  if (!trimmed || trimmed.length > 240 || hasControlChar(trimmed)) return false;
  if (trimmed.startsWith('/') || trimmed.startsWith('\\')) return false;
  if (trimmed.includes('\\') || SCHEME_PATTERN.test(trimmed)) return false;
  if (trimmed.includes('%')) return false;
  const segments = trimmed.split('/');
  for (const segment of segments) {
    if (!segment || segment === '.' || segment === '..') return false;
  }
  return true;
}

export function threadStorageKey(documentId: string): string {
  return `doc-review/${documentId}`;
}

export function detectDocumentFormat(nameOrId: string): DocumentFormat {
  const lower = nameOrId.toLowerCase();
  const dot = lower.lastIndexOf('.');
  if (dot >= 0) {
    const ext = lower.slice(dot + 1);
    if (ext === 'markdown' || ext === 'md') return 'md';
    if (ext === 'pdf') return 'pdf';
    if (ext === 'docx') return 'docx';
    if (ext === 'pptx') return 'pptx';
    if (ext === 'xlsx') return 'xlsx';
    if (ext === 'htm' || ext === 'html') return 'html';
  }
  return 'md';
}

export function isValidAnchor(anchor: ReviewAnchor): boolean {
  switch (anchor.kind) {
    case 'line': {
      if (!Number.isInteger(anchor.lineStart) || anchor.lineStart < 1) {
        return false;
      }
      if (
        anchor.lineEnd !== undefined &&
        (!Number.isInteger(anchor.lineEnd) || anchor.lineEnd < anchor.lineStart)
      ) {
        return false;
      }
      return true;
    }
    case 'page':
      return Number.isInteger(anchor.page) && anchor.page >= 1;
    case 'slide':
      return Number.isInteger(anchor.slide) && anchor.slide >= 1;
    case 'sheet':
      return (
        anchor.sheet.trim().length > 0 &&
        anchor.sheet.length <= 64 &&
        !hasControlChar(anchor.sheet) &&
        CELL_REF_PATTERN.test(anchor.cell.trim())
      );
    case 'selector': {
      const sel = anchor.selector.trim();
      return sel.length > 0 && sel.length <= 200 && !hasControlChar(sel);
    }
  }
}

export function parseAnchorInput(
  format: DocumentFormat,
  raw: string
): ReviewAnchor {
  const trimmed = raw.trim();
  if (!trimmed || hasControlChar(trimmed)) {
    throw new DocReviewError('invalid_anchor', 'Anchor location is invalid.');
  }
  if (format === 'xlsx') {
    const bang = trimmed.indexOf('!');
    if (bang <= 0 || bang === trimmed.length - 1) {
      throw new DocReviewError(
        'invalid_anchor',
        'Use SheetName!CellRef format for spreadsheets.'
      );
    }
    const anchor: ReviewAnchor = {
      kind: 'sheet',
      sheet: trimmed.slice(0, bang).trim(),
      cell: trimmed
        .slice(bang + 1)
        .trim()
        .toUpperCase(),
    };
    if (!isValidAnchor(anchor)) {
      throw new DocReviewError(
        'invalid_anchor',
        'Spreadsheet cell is invalid.'
      );
    }
    return anchor;
  }
  if (format === 'pdf' || format === 'docx') {
    const digits = trimmed.replace(/^page\s*/i, '');
    const page = Number(digits);
    const anchor: ReviewAnchor = { kind: 'page', page };
    if (!isValidAnchor(anchor)) {
      throw new DocReviewError('invalid_anchor', 'Page number must be >= 1.');
    }
    return anchor;
  }
  if (format === 'pptx') {
    const digits = trimmed.replace(/^slide\s*/i, '');
    const slide = Number(digits);
    const anchor: ReviewAnchor = { kind: 'slide', slide };
    if (!isValidAnchor(anchor)) {
      throw new DocReviewError('invalid_anchor', 'Slide number must be >= 1.');
    }
    return anchor;
  }
  if (format === 'html' && !/^\d+(-\d+)?$/.test(trimmed)) {
    const anchor: ReviewAnchor = { kind: 'selector', selector: trimmed };
    if (!isValidAnchor(anchor)) {
      throw new DocReviewError('invalid_anchor', 'Selector is invalid.');
    }
    return anchor;
  }
  const lineRange = trimmed
    .replace(/^lines?\s*/i, '')
    .match(/^(\d+)(?:-(\d+))?$/);
  if (!lineRange) {
    if (format === 'md' || format === 'html') {
      const anchor: ReviewAnchor = { kind: 'selector', selector: trimmed };
      if (!isValidAnchor(anchor)) {
        throw new DocReviewError(
          'invalid_anchor',
          'Anchor selector is invalid.'
        );
      }
      return anchor;
    }
    throw new DocReviewError('invalid_anchor', 'Line range is invalid.');
  }
  const lineStart = Number(lineRange[1]);
  const lineEnd = lineRange[2] ? Number(lineRange[2]) : undefined;
  const anchor: ReviewAnchor =
    lineEnd !== undefined
      ? { kind: 'line', lineStart, lineEnd }
      : { kind: 'line', lineStart };
  if (!isValidAnchor(anchor)) {
    throw new DocReviewError('invalid_anchor', 'Line range is invalid.');
  }
  return anchor;
}

export function formatAnchorLabel(anchor: ReviewAnchor): string {
  switch (anchor.kind) {
    case 'line':
      return anchor.lineEnd && anchor.lineEnd > anchor.lineStart
        ? `Lines ${anchor.lineStart}-${anchor.lineEnd}`
        : `Line ${anchor.lineStart}`;
    case 'page':
      return `Page ${anchor.page}`;
    case 'slide':
      return `Slide ${anchor.slide}`;
    case 'sheet':
      return `${anchor.sheet}!${anchor.cell}`;
    case 'selector':
      return `Selector ${anchor.selector}`;
  }
}

export function filterComments(
  comments: readonly ReviewComment[],
  status: CommentFilter
): ReviewComment[] {
  if (status === 'all') return [...comments];
  return comments.filter((comment) => comment.status === status);
}

function emptyThread(documentId: string): ReviewThread {
  return {
    documentId,
    format: detectDocumentFormat(documentId),
    revision: 0,
    comments: [],
  };
}

function isRevisionMismatch(err: unknown): boolean {
  return (
    typeof err === 'object' &&
    err !== null &&
    'code' in err &&
    (err as { code?: unknown }).code === 'invalid_input'
  );
}

export async function loadReviewThread(
  host: Host,
  documentId: string
): Promise<ReviewThread> {
  if (!isSafeDocumentId(documentId)) {
    throw new DocReviewError('invalid_document_id', 'Invalid document id.');
  }
  const stored = await host.storage.get<ReviewThread>(
    threadStorageKey(documentId)
  );
  if (!stored) return emptyThread(documentId);
  return {
    documentId,
    format: stored.value.format ?? detectDocumentFormat(documentId),
    revision: stored.revision,
    comments: Array.isArray(stored.value.comments) ? stored.value.comments : [],
  };
}

async function persistThread(
  host: Host,
  thread: ReviewThread,
  expectedRevision?: number
): Promise<ReviewThread> {
  const key = threadStorageKey(thread.documentId);
  try {
    const saved = await host.storage.set(
      key,
      {
        documentId: thread.documentId,
        format: thread.format,
        revision: (expectedRevision ?? thread.revision) + 1,
        comments: thread.comments,
      },
      expectedRevision !== undefined
        ? { ifRevision: expectedRevision }
        : undefined
    );
    return {
      documentId: thread.documentId,
      format: thread.format,
      revision: saved.revision,
      comments: thread.comments,
    };
  } catch (err) {
    if (isRevisionMismatch(err)) {
      throw new DocReviewError(
        'revision_conflict',
        'Review thread changed before saving.'
      );
    }
    throw err;
  }
}

export interface AddCommentInput {
  readonly documentId: string;
  readonly format: DocumentFormat;
  readonly anchor: ReviewAnchor;
  readonly authorId: string;
  readonly body: string;
  readonly commentId?: string;
  readonly nowIso?: string;
}

export async function addComment(
  host: Host,
  input: AddCommentInput
): Promise<ReviewComment> {
  if (!isSafeDocumentId(input.documentId)) {
    throw new DocReviewError('invalid_document_id', 'Invalid document id.');
  }
  const trimmedBody = input.body.trim();
  if (!trimmedBody || utf8ByteLength(trimmedBody) > MAX_COMMENT_BODY_BYTES) {
    throw new DocReviewError('invalid_comment', 'Invalid comment body.');
  }
  if (!isValidAnchor(input.anchor)) {
    throw new DocReviewError('invalid_anchor', 'Invalid comment anchor.');
  }
  const current = await loadReviewThread(host, input.documentId);
  const timestamp = input.nowIso ?? new Date().toISOString();
  const comment: ReviewComment = {
    id:
      input.commentId ??
      `cmt-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
    documentId: input.documentId,
    format: input.format,
    anchor: input.anchor,
    authorId: input.authorId || 'reviewer',
    body: trimmedBody,
    status: 'open',
    revision: 1,
    createdAt: timestamp,
    updatedAt: timestamp,
    replies: [],
  };
  await persistThread(
    host,
    {
      ...current,
      format: input.format,
      comments: [...current.comments, comment],
    },
    current.revision > 0 ? current.revision : undefined
  );
  return comment;
}

export interface ReplyCommentInput {
  readonly documentId: string;
  readonly commentId: string;
  readonly authorId: string;
  readonly body: string;
  readonly ifRevision?: number;
  readonly nowIso?: string;
}

export async function replyToComment(
  host: Host,
  input: ReplyCommentInput
): Promise<ReviewComment> {
  const trimmedBody = input.body.trim();
  if (!trimmedBody || utf8ByteLength(trimmedBody) > MAX_COMMENT_BODY_BYTES) {
    throw new DocReviewError('invalid_comment', 'Invalid reply body.');
  }
  const current = await loadReviewThread(host, input.documentId);
  const index = current.comments.findIndex((c) => c.id === input.commentId);
  if (index < 0) {
    throw new DocReviewError('comment_not_found', 'Review comment not found.');
  }
  const existing = current.comments[index];
  if (
    input.ifRevision !== undefined &&
    existing.revision !== input.ifRevision
  ) {
    throw new DocReviewError(
      'revision_conflict',
      `Comment revision mismatch: expected ${input.ifRevision}, actual ${existing.revision}.`
    );
  }
  const timestamp = input.nowIso ?? new Date().toISOString();
  const reply: ReviewReply = {
    id: `rpl-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
    authorId: input.authorId || 'reviewer',
    body: trimmedBody,
    createdAt: timestamp,
  };
  const updated: ReviewComment = {
    ...existing,
    revision: existing.revision + 1,
    updatedAt: timestamp,
    replies: [...existing.replies, reply],
  };
  const comments = [...current.comments];
  comments[index] = updated;
  await persistThread(host, { ...current, comments }, current.revision);
  return updated;
}

export interface SetCommentStatusInput {
  readonly documentId: string;
  readonly commentId: string;
  readonly status: CommentStatus;
  readonly actorId: string;
  readonly ifRevision?: number;
  readonly nowIso?: string;
}

export async function setCommentStatus(
  host: Host,
  input: SetCommentStatusInput
): Promise<ReviewComment> {
  const current = await loadReviewThread(host, input.documentId);
  const index = current.comments.findIndex((c) => c.id === input.commentId);
  if (index < 0) {
    throw new DocReviewError('comment_not_found', 'Review comment not found.');
  }
  const existing = current.comments[index];
  if (
    input.ifRevision !== undefined &&
    existing.revision !== input.ifRevision
  ) {
    throw new DocReviewError(
      'revision_conflict',
      `Comment revision mismatch: expected ${input.ifRevision}, actual ${existing.revision}.`
    );
  }
  const timestamp = input.nowIso ?? new Date().toISOString();
  const updated: ReviewComment = {
    ...existing,
    status: input.status,
    revision: existing.revision + 1,
    updatedAt: timestamp,
    resolvedBy: input.status === 'resolved' ? input.actorId : undefined,
  };
  const comments = [...current.comments];
  comments[index] = updated;
  await persistThread(host, { ...current, comments }, current.revision);
  return updated;
}

function escapeMarkdownText(text: string): string {
  return text.replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

export function exportReviewSummary(
  thread: ReviewThread,
  format: ExportFormat,
  statusFilter: CommentFilter = 'all'
): string {
  const items = filterComments(thread.comments, statusFilter);
  if (format === 'json') {
    const openCount = items.filter((c) => c.status === 'open').length;
    const resolvedCount = items.filter((c) => c.status === 'resolved').length;
    return JSON.stringify(
      {
        documentId: thread.documentId,
        format: thread.format,
        filter: statusFilter,
        counts: {
          total: items.length,
          open: openCount,
          resolved: resolvedCount,
        },
        comments: items,
      },
      null,
      2
    );
  }
  const openCount = items.filter((c) => c.status === 'open').length;
  const resolvedCount = items.filter((c) => c.status === 'resolved').length;
  const lines: string[] = [
    `# Review summary: ${escapeMarkdownText(thread.documentId)}`,
    '',
    `- Format: ${thread.format}`,
    `- Filter: ${statusFilter}`,
    `- Total: ${items.length} (open: ${openCount}, resolved: ${resolvedCount})`,
    '',
  ];
  for (const comment of items) {
    lines.push(
      `## [${comment.status}] ${escapeMarkdownText(formatAnchorLabel(comment.anchor))} (r${comment.revision})`
    );
    lines.push(`- Author: ${escapeMarkdownText(comment.authorId)}`);
    lines.push(`- Comment: ${escapeMarkdownText(comment.body)}`);
    if (comment.resolvedBy) {
      lines.push(`- Resolved by: ${escapeMarkdownText(comment.resolvedBy)}`);
    }
    for (const reply of comment.replies) {
      lines.push(
        `  - Reply (${escapeMarkdownText(reply.authorId)}): ${escapeMarkdownText(reply.body)}`
      );
    }
    lines.push('');
  }
  return lines.join('\n').trimEnd();
}

function isDocumentFormat(value: unknown): value is DocumentFormat {
  return (
    typeof value === 'string' &&
    (DOC_FORMATS as readonly string[]).includes(value)
  );
}

function parseBundleAnchor(raw: unknown): ReviewAnchor {
  if (typeof raw !== 'object' || raw === null || !('kind' in raw)) {
    throw new DocReviewError(
      'invalid_anchor',
      'Bundle anchor is missing kind.'
    );
  }
  const obj = raw as Record<string, unknown>;
  let anchor: ReviewAnchor;
  switch (obj.kind) {
    case 'line':
      anchor = {
        kind: 'line',
        lineStart: Number(obj.lineStart),
        lineEnd: obj.lineEnd !== undefined ? Number(obj.lineEnd) : undefined,
      };
      break;
    case 'page':
      anchor = {
        kind: 'page',
        page: Number(obj.page),
        excerpt: typeof obj.excerpt === 'string' ? obj.excerpt : undefined,
      };
      break;
    case 'slide':
      anchor = {
        kind: 'slide',
        slide: Number(obj.slide),
        excerpt: typeof obj.excerpt === 'string' ? obj.excerpt : undefined,
      };
      break;
    case 'sheet':
      anchor = {
        kind: 'sheet',
        sheet: typeof obj.sheet === 'string' ? obj.sheet : '',
        cell: typeof obj.cell === 'string' ? obj.cell : '',
      };
      break;
    case 'selector':
      anchor = {
        kind: 'selector',
        selector: typeof obj.selector === 'string' ? obj.selector : '',
      };
      break;
    default:
      throw new DocReviewError('invalid_anchor', 'Unsupported anchor kind.');
  }
  if (!isValidAnchor(anchor)) {
    throw new DocReviewError('invalid_anchor', 'Bundle anchor is invalid.');
  }
  return anchor;
}

export async function validateAndImportBundle(
  host: Host,
  documentId: string,
  bundleRaw: string,
  maxBytes: number = DEFAULT_MAX_IMPORT_BYTES
): Promise<{ imported: number; total: number }> {
  if (!isSafeDocumentId(documentId)) {
    throw new DocReviewError('invalid_document_id', 'Invalid document id.');
  }
  if (utf8ByteLength(bundleRaw) > maxBytes) {
    throw new DocReviewError(
      'bundle_too_large',
      `Bundle exceeds ${maxBytes} bytes.`
    );
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(bundleRaw);
  } catch {
    throw new DocReviewError('bundle_malformed', 'Bundle is not valid JSON.');
  }
  if (typeof parsed !== 'object' || parsed === null) {
    throw new DocReviewError(
      'bundle_malformed',
      'Bundle must be a JSON object.'
    );
  }
  const bundle = parsed as Record<string, unknown>;
  if (
    typeof bundle.sourcePath !== 'string' ||
    !isSafeImportPath(bundle.sourcePath)
  ) {
    throw new DocReviewError(
      'bundle_unsafe_path',
      'Bundle sourcePath is missing or unsafe.'
    );
  }
  if (!Array.isArray(bundle.comments)) {
    throw new DocReviewError(
      'bundle_malformed',
      'Bundle comments must be an array.'
    );
  }
  if (bundle.comments.length > MAX_IMPORT_COMMENTS) {
    throw new DocReviewError(
      'bundle_too_large',
      `Bundle exceeds ${MAX_IMPORT_COMMENTS} comments.`
    );
  }
  const detectedFormat = isDocumentFormat(bundle.format)
    ? bundle.format
    : detectDocumentFormat(bundle.sourcePath);
  const current = await loadReviewThread(host, documentId);
  const existingIds = new Set(current.comments.map((c) => c.id));
  const additions: ReviewComment[] = [];
  const nowIso = new Date().toISOString();

  for (const item of bundle.comments) {
    if (typeof item !== 'object' || item === null) {
      throw new DocReviewError(
        'bundle_malformed',
        'Each bundle comment must be an object.'
      );
    }
    const row = item as Record<string, unknown>;
    const id = typeof row.id === 'string' ? row.id.trim() : '';
    const body = typeof row.body === 'string' ? row.body.trim() : '';
    const authorId =
      typeof row.authorId === 'string' && row.authorId.trim()
        ? row.authorId.trim()
        : 'imported';
    const status: CommentStatus =
      row.status === 'resolved' ? 'resolved' : 'open';
    if (!id || id.length > 64 || hasControlChar(id)) {
      throw new DocReviewError('bundle_malformed', 'Comment id is invalid.');
    }
    if (!body || utf8ByteLength(body) > MAX_COMMENT_BODY_BYTES) {
      throw new DocReviewError('invalid_comment', 'Comment body is invalid.');
    }
    const anchor = parseBundleAnchor(row.anchor);
    if (existingIds.has(id)) continue;
    existingIds.add(id);
    additions.push({
      id,
      documentId,
      format: isDocumentFormat(row.format) ? row.format : detectedFormat,
      anchor,
      authorId,
      body,
      status,
      revision: 1,
      createdAt: typeof row.createdAt === 'string' ? row.createdAt : nowIso,
      updatedAt: nowIso,
      resolvedBy:
        status === 'resolved' && typeof row.resolvedBy === 'string'
          ? row.resolvedBy
          : undefined,
      replies: [],
    });
  }

  const nextComments = [...current.comments, ...additions];
  if (additions.length > 0) {
    await persistThread(
      host,
      {
        ...current,
        format: detectedFormat,
        comments: nextComments,
      },
      current.revision > 0 ? current.revision : undefined
    );
  }
  return { imported: additions.length, total: nextComments.length };
}
