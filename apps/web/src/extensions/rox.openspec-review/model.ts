// Domain model, diff builder, and state machine for `rox.openspec-review`.

import type { Host } from '@rox-one/extension-sdk';

export const SEVERITIES = ['blocker', 'major', 'minor', 'nit'] as const;
export type CommentSeverity = (typeof SEVERITIES)[number];
export type SeverityFilter = CommentSeverity | 'all';

export type OpenspecStatus = 'open' | 'applied' | 'dismissed' | 'resolved';
export type StatusFilter = OpenspecStatus | 'all';
export type OpenspecAction = 'apply' | 'dismiss' | 'resolve' | 'reopen';

export interface OpenspecComment {
  readonly id: string;
  readonly specId: string;
  readonly section: string;
  readonly authorId: string;
  readonly severity: CommentSeverity;
  readonly status: OpenspecStatus;
  readonly summary: string;
  readonly body: string;
  readonly beforeSnippet: string;
  readonly afterSnippet: string;
  readonly revision: number;
  readonly createdAt: string;
  readonly updatedAt: string;
  readonly resolvedBy?: string;
  readonly resolutionNote?: string;
}

export interface OpenspecThread {
  readonly specId: string;
  readonly revision: number;
  readonly comments: readonly OpenspecComment[];
}

export interface DiffViewFileDescriptor {
  readonly path: string;
  readonly kind: 'modified';
  readonly additions: number;
  readonly deletions: number;
  readonly binary: false;
  readonly patchOmitted: false;
}

export type OpenspecErrorCode =
  | 'invalid_spec_id'
  | 'comment_not_found'
  | 'revision_conflict'
  | 'invalid_transition'
  | 'invalid_note';

export class OpenspecError extends Error {
  constructor(
    readonly code: OpenspecErrorCode,
    message: string
  ) {
    super(message);
    this.name = 'OpenspecError';
  }
}

export const MAX_NOTE_BYTES = 2000;
const SAFE_SPEC_ID_PATTERN = /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/;

const TRANSITION_TARGETS: Record<
  OpenspecStatus,
  Partial<Record<OpenspecAction, OpenspecStatus>>
> = {
  open: {
    apply: 'applied',
    dismiss: 'dismissed',
    resolve: 'resolved',
  },
  applied: {
    resolve: 'resolved',
    reopen: 'open',
  },
  dismissed: {
    resolve: 'resolved',
    reopen: 'open',
  },
  resolved: {
    reopen: 'open',
  },
};

function hasControlChar(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code < 0x20 || code === 0x7f) return true;
  }
  return false;
}

export function isSafeSpecId(specId: string): boolean {
  if (!specId || hasControlChar(specId)) return false;
  if (specId.includes('..') || specId.includes('/') || specId.includes('\\')) {
    return false;
  }
  return SAFE_SPEC_ID_PATTERN.test(specId);
}

export function specStorageKey(specId: string): string {
  return `openspec-review/${specId}`;
}

export function nextStatusForAction(
  current: OpenspecStatus,
  action: OpenspecAction
): OpenspecStatus {
  const next = TRANSITION_TARGETS[current][action];
  if (!next) {
    throw new OpenspecError(
      'invalid_transition',
      `Cannot perform ${action} from status ${current}.`
    );
  }
  return next;
}

export function allowedActionsForStatus(
  status: OpenspecStatus
): OpenspecAction[] {
  return Object.keys(TRANSITION_TARGETS[status]) as OpenspecAction[];
}

export function buildSpecPatch(comment: OpenspecComment): {
  file: DiffViewFileDescriptor;
  patch: string;
} {
  const safeSection =
    comment.section
      .toLowerCase()
      .replace(/[^a-z0-9_-]+/g, '-')
      .replace(/^-+|-+$/g, '') || 'section';
  const path = `${comment.specId}/${safeSection}.md`;
  const oldLines =
    comment.beforeSnippet === '' ? [] : comment.beforeSnippet.split('\n');
  const newLines =
    comment.afterSnippet === '' ? [] : comment.afterSnippet.split('\n');
  const max = Math.max(oldLines.length, newLines.length);
  const body: string[] = [];
  let additions = 0;
  let deletions = 0;

  for (let i = 0; i < max; i += 1) {
    const prev = oldLines[i];
    const next = newLines[i];
    if (prev === next && prev !== undefined) {
      body.push(` ${prev}`);
    } else {
      if (prev !== undefined) {
        deletions += 1;
        body.push(`-${prev}`);
      }
      if (next !== undefined) {
        additions += 1;
        body.push(`+${next}`);
      }
    }
  }

  const patch = [
    `diff --git a/${path} b/${path}`,
    `--- a/${path}`,
    `+++ b/${path}`,
    `@@ -1,${oldLines.length} +1,${newLines.length} @@`,
    ...body,
  ].join('\n');

  return {
    file: {
      path,
      kind: 'modified',
      additions,
      deletions,
      binary: false,
      patchOmitted: false,
    },
    patch,
  };
}

export function filterOpenspecComments(
  comments: readonly OpenspecComment[],
  statusFilter: StatusFilter,
  severityFilter: SeverityFilter
): OpenspecComment[] {
  return comments.filter((comment) => {
    if (statusFilter !== 'all' && comment.status !== statusFilter) return false;
    if (severityFilter !== 'all' && comment.severity !== severityFilter) {
      return false;
    }
    return true;
  });
}

function escapeMarkdown(value: string): string {
  return value.replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

export function exportOpenspecMarkdown(
  specId: string,
  comments: readonly OpenspecComment[],
  statusFilter: StatusFilter = 'all'
): string {
  const items = filterOpenspecComments(comments, statusFilter, 'all');
  const counts: Record<CommentSeverity, number> = {
    blocker: 0,
    major: 0,
    minor: 0,
    nit: 0,
  };
  for (const item of items) counts[item.severity] += 1;

  const lines: string[] = [
    `# OpenSpec review: ${escapeMarkdown(specId)}`,
    '',
    `- Filter: ${statusFilter}`,
    `- Total: ${items.length}`,
    `- Severity counts: blocker=${counts.blocker}, major=${counts.major}, minor=${counts.minor}, nit=${counts.nit}`,
    '',
  ];

  for (const item of items) {
    lines.push(
      `## [${item.severity}] [${item.status}] ${escapeMarkdown(item.section)}: ${escapeMarkdown(item.summary)} (r${item.revision})`
    );
    lines.push(`- Author: ${escapeMarkdown(item.authorId)}`);
    lines.push(`- Details: ${escapeMarkdown(item.body)}`);
    if (item.resolvedBy) {
      lines.push(`- Updated by: ${escapeMarkdown(item.resolvedBy)}`);
    }
    if (item.resolutionNote) {
      lines.push(`- Note: ${escapeMarkdown(item.resolutionNote)}`);
    }
    const diff = buildSpecPatch(item);
    lines.push('```diff');
    lines.push(escapeMarkdown(diff.patch));
    lines.push('```');
    lines.push('');
  }

  return lines.join('\n').trimEnd();
}

function isRevisionMismatch(err: unknown): boolean {
  return (
    typeof err === 'object' &&
    err !== null &&
    'code' in err &&
    (err as { code?: unknown }).code === 'invalid_input'
  );
}

export async function loadOpenspecThread(
  host: Host,
  specId: string
): Promise<OpenspecThread> {
  if (!isSafeSpecId(specId)) {
    throw new OpenspecError('invalid_spec_id', 'Invalid specification id.');
  }
  const stored = await host.storage.get<OpenspecThread>(specStorageKey(specId));
  if (!stored) {
    return { specId, revision: 0, comments: [] };
  }
  return {
    specId,
    revision: stored.revision,
    comments: Array.isArray(stored.value.comments) ? stored.value.comments : [],
  };
}

export async function saveOpenspecThread(
  host: Host,
  thread: OpenspecThread,
  ifRevision?: number
): Promise<OpenspecThread> {
  if (!isSafeSpecId(thread.specId)) {
    throw new OpenspecError('invalid_spec_id', 'Invalid specification id.');
  }
  try {
    const saved = await host.storage.set(
      specStorageKey(thread.specId),
      {
        specId: thread.specId,
        revision: (ifRevision ?? thread.revision) + 1,
        comments: thread.comments,
      },
      ifRevision !== undefined ? { ifRevision } : undefined
    );
    return {
      specId: thread.specId,
      revision: saved.revision,
      comments: thread.comments,
    };
  } catch (err) {
    if (isRevisionMismatch(err)) {
      throw new OpenspecError(
        'revision_conflict',
        'Specification thread changed before saving.'
      );
    }
    throw err;
  }
}

export interface TransitionCommentInput {
  readonly specId: string;
  readonly commentId: string;
  readonly action: OpenspecAction;
  readonly ifRevision: number;
  readonly actorId: string;
  readonly note?: string;
  readonly nowIso?: string;
}

export async function transitionOpenspecComment(
  host: Host,
  input: TransitionCommentInput
): Promise<OpenspecComment> {
  const note = input.note?.trim();
  if (note && new TextEncoder().encode(note).length > MAX_NOTE_BYTES) {
    throw new OpenspecError('invalid_note', 'Resolution note is too long.');
  }
  const thread = await loadOpenspecThread(host, input.specId);
  const idx = thread.comments.findIndex((c) => c.id === input.commentId);
  if (idx < 0) {
    throw new OpenspecError('comment_not_found', 'OpenSpec comment not found.');
  }
  const existing = thread.comments[idx];
  if (existing.revision !== input.ifRevision) {
    throw new OpenspecError(
      'revision_conflict',
      `Revision conflict: expected ${input.ifRevision}, actual ${existing.revision}.`
    );
  }
  const nextStatus = nextStatusForAction(existing.status, input.action);
  const timestamp = input.nowIso ?? new Date().toISOString();
  const updated: OpenspecComment = {
    ...existing,
    status: nextStatus,
    revision: existing.revision + 1,
    updatedAt: timestamp,
    resolvedBy: nextStatus === 'open' ? undefined : input.actorId,
    resolutionNote:
      nextStatus === 'open' ? undefined : note || existing.resolutionNote,
  };
  const comments = [...thread.comments];
  comments[idx] = updated;
  await saveOpenspecThread(
    host,
    { ...thread, comments },
    thread.revision > 0 ? thread.revision : undefined
  );
  return updated;
}
