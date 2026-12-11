// Core proposal model for `rox.shared-notes`.
// Adapted proposal state machine (pending/accepted/rejected/undone + expectedVersion)
// from get-bb/bb plugins/docs (MIT, Copyright (c) 2026 Michael Yong).
// Extended for multi-block independent proposals, concurrent multi-user acceptance,
// and selective inverse-op undo/redo without losing other users' accepted edits.

import type { Host } from '@macro-inc/extension-sdk';

export type ProposalStatus = 'pending' | 'accepted' | 'rejected' | 'undone';
export type ProposalAction = 'accept' | 'reject' | 'undo' | 'redo';
export type AccessRole = 'editor' | 'viewer';

export interface NoteBlock {
  readonly id: string;
  readonly text: string;
  readonly revision: number;
  readonly lastProposalId?: string;
}

export interface SharedNote {
  readonly documentId: string;
  readonly title: string;
  readonly revision: number;
  readonly blocks: readonly NoteBlock[];
}

export interface NoteProposal {
  readonly id: string;
  readonly documentId: string;
  readonly blockId: string;
  readonly authorId: string;
  readonly version: number;
  readonly baseRevision: number;
  readonly baseBlockText: string;
  readonly proposedText: string;
  readonly summary: string;
  readonly status: ProposalStatus;
  readonly resolvedBy?: string;
  readonly appliedBlockRevision?: number;
  readonly createdAt: string;
}

export type ProposalErrorCode =
  | 'proposal_stale'
  | 'proposal_not_pending'
  | 'version_conflict'
  | 'nothing_to_undo'
  | 'undo_conflict'
  | 'document_not_found'
  | 'forbidden'
  | 'proposal_too_large';

export class SharedNoteError extends Error {
  constructor(
    readonly code: ProposalErrorCode,
    message: string
  ) {
    super(message);
    this.name = 'SharedNoteError';
  }
}

export interface BlockDiffLine {
  readonly kind: 'removed' | 'added' | 'unchanged';
  readonly text: string;
}

export function computeBlockDiff(
  before: string,
  after: string
): BlockDiffLine[] {
  const oldLines = before.split('\n');
  const newLines = after.split('\n');
  const lines: BlockDiffLine[] = [];
  const max = Math.max(oldLines.length, newLines.length);
  for (let i = 0; i < max; i += 1) {
    const prev = oldLines[i];
    const next = newLines[i];
    if (prev === next && prev !== undefined) {
      lines.push({ kind: 'unchanged', text: prev });
    } else {
      if (prev !== undefined) lines.push({ kind: 'removed', text: prev });
      if (next !== undefined) lines.push({ kind: 'added', text: next });
    }
  }
  return lines;
}

export function noteKey(documentId: string): string {
  return `note/${documentId}`;
}

export function proposalKey(documentId: string, proposalId: string): string {
  return `proposal/${documentId}/${proposalId}`;
}

export function proposalPrefix(documentId: string): string {
  return `proposal/${documentId}/`;
}

export async function saveNote(
  host: Host,
  note: SharedNote
): Promise<SharedNote> {
  await host.storage.set(noteKey(note.documentId), note);
  return note;
}

export async function loadNote(
  host: Host,
  documentId: string
): Promise<SharedNote | undefined> {
  const entry = await host.storage.get<SharedNote>(noteKey(documentId));
  return entry?.value;
}

export async function listProposals(
  host: Host,
  documentId: string
): Promise<NoteProposal[]> {
  const keys = await host.storage.list({ prefix: proposalPrefix(documentId) });
  const results: NoteProposal[] = [];
  for (const key of keys) {
    const entry = await host.storage.get<NoteProposal>(key);
    if (entry?.value) results.push(entry.value);
  }
  return results.sort((a, b) => a.id.localeCompare(b.id));
}

export async function createProposal(
  host: Host,
  params: {
    documentId: string;
    proposalId: string;
    blockId: string;
    authorId: string;
    proposedText: string;
    summary?: string;
    baseRevision?: number;
    createdAt?: string;
  }
): Promise<NoteProposal> {
  const maxBytes = host.settings.get<number>('max-proposal-bytes') ?? 262144;
  if (new TextEncoder().encode(params.proposedText).length > maxBytes) {
    throw new SharedNoteError(
      'proposal_too_large',
      'Proposal exceeds max-proposal-bytes'
    );
  }
  const note = await loadNote(host, params.documentId);
  if (!note) {
    throw new SharedNoteError(
      'document_not_found',
      `Document ${params.documentId} not found`
    );
  }
  const block = note.blocks.find((b) => b.id === params.blockId);
  if (!block) {
    throw new SharedNoteError(
      'document_not_found',
      `Block ${params.blockId} not found`
    );
  }
  if (
    params.baseRevision !== undefined &&
    params.baseRevision < block.revision
  ) {
    throw new SharedNoteError(
      'proposal_stale',
      'Base revision is older than current block revision'
    );
  }
  const existing = await host.storage.get<NoteProposal>(
    proposalKey(params.documentId, params.proposalId)
  );
  if (existing?.value) {
    return existing.value;
  }
  const proposal: NoteProposal = {
    id: params.proposalId,
    documentId: params.documentId,
    blockId: params.blockId,
    authorId: params.authorId,
    version: 1,
    baseRevision: block.revision,
    baseBlockText: block.text,
    proposedText: params.proposedText,
    summary: params.summary ?? '',
    status: 'pending',
    createdAt: params.createdAt ?? new Date(0).toISOString(),
  };
  await host.storage.set(
    proposalKey(params.documentId, params.proposalId),
    proposal
  );
  return proposal;
}

export async function resolveProposal(
  host: Host,
  params: {
    documentId: string;
    proposalId: string;
    action: ProposalAction;
    expectedVersion: number;
    actorId: string;
    role: AccessRole;
  }
): Promise<{ note: SharedNote; proposal: NoteProposal }> {
  if (params.role !== 'editor') {
    throw new SharedNoteError('forbidden', 'Caller lacks edit access');
  }
  const note = await loadNote(host, params.documentId);
  if (!note) {
    throw new SharedNoteError(
      'document_not_found',
      `Document ${params.documentId} not found`
    );
  }
  const stored = await host.storage.get<NoteProposal>(
    proposalKey(params.documentId, params.proposalId)
  );
  if (!stored?.value) {
    throw new SharedNoteError(
      'document_not_found',
      `Proposal ${params.proposalId} not found`
    );
  }
  const current = stored.value;
  if (current.version !== params.expectedVersion) {
    throw new SharedNoteError(
      'version_conflict',
      `Expected version ${params.expectedVersion}, actual ${current.version}`
    );
  }

  const blockIndex = note.blocks.findIndex((b) => b.id === current.blockId);
  if (blockIndex < 0) {
    throw new SharedNoteError(
      'document_not_found',
      `Block ${current.blockId} not found`
    );
  }
  const block = note.blocks[blockIndex]!;

  if (params.action === 'accept') {
    if (current.status !== 'pending') {
      throw new SharedNoteError(
        'proposal_not_pending',
        'Proposal is not pending'
      );
    }
    if (block.revision !== current.baseRevision) {
      throw new SharedNoteError(
        'proposal_stale',
        'Block changed after proposal was created'
      );
    }
    const nextBlockRevision = block.revision + 1;
    const nextBlocks = note.blocks.map((b, i) =>
      i === blockIndex
        ? {
            ...b,
            text: current.proposedText,
            revision: nextBlockRevision,
            lastProposalId: current.id,
          }
        : b
    );
    const nextNote: SharedNote = {
      ...note,
      revision: note.revision + 1,
      blocks: nextBlocks,
    };
    const nextProposal: NoteProposal = {
      ...current,
      version: current.version + 1,
      status: 'accepted',
      resolvedBy: params.actorId,
      appliedBlockRevision: nextBlockRevision,
    };
    await host.storage.set(noteKey(note.documentId), nextNote);
    await host.storage.set(
      proposalKey(note.documentId, current.id),
      nextProposal
    );
    return { note: nextNote, proposal: nextProposal };
  }

  if (params.action === 'reject') {
    if (current.status !== 'pending') {
      throw new SharedNoteError(
        'proposal_not_pending',
        'Proposal is not pending'
      );
    }
    const nextProposal: NoteProposal = {
      ...current,
      version: current.version + 1,
      status: 'rejected',
      resolvedBy: params.actorId,
    };
    await host.storage.set(
      proposalKey(note.documentId, current.id),
      nextProposal
    );
    return { note, proposal: nextProposal };
  }

  if (params.action === 'undo') {
    if (
      current.status !== 'accepted' ||
      current.appliedBlockRevision === undefined
    ) {
      throw new SharedNoteError(
        'nothing_to_undo',
        'Proposal has no accepted change to undo'
      );
    }
    if (
      block.revision !== current.appliedBlockRevision ||
      block.lastProposalId !== current.id
    ) {
      throw new SharedNoteError(
        'undo_conflict',
        'A later edit modified the same block'
      );
    }
    const revertedRevision = block.revision + 1;
    const nextBlocks = note.blocks.map((b, i) =>
      i === blockIndex
        ? {
            ...b,
            text: current.baseBlockText,
            revision: revertedRevision,
            lastProposalId: undefined,
          }
        : b
    );
    const nextNote: SharedNote = {
      ...note,
      revision: note.revision + 1,
      blocks: nextBlocks,
    };
    const nextProposal: NoteProposal = {
      ...current,
      version: current.version + 1,
      status: 'undone',
      resolvedBy: params.actorId,
      appliedBlockRevision: revertedRevision,
    };
    await host.storage.set(noteKey(note.documentId), nextNote);
    await host.storage.set(
      proposalKey(note.documentId, current.id),
      nextProposal
    );
    return { note: nextNote, proposal: nextProposal };
  }

  // redo
  if (
    current.status !== 'undone' ||
    current.appliedBlockRevision === undefined
  ) {
    throw new SharedNoteError('nothing_to_undo', 'Proposal is not undone');
  }
  if (block.revision !== current.appliedBlockRevision) {
    throw new SharedNoteError('undo_conflict', 'Block changed after undo');
  }
  const redoneRevision = block.revision + 1;
  const nextBlocks = note.blocks.map((b, i) =>
    i === blockIndex
      ? {
          ...b,
          text: current.proposedText,
          revision: redoneRevision,
          lastProposalId: current.id,
        }
      : b
  );
  const nextNote: SharedNote = {
    ...note,
    revision: note.revision + 1,
    blocks: nextBlocks,
  };
  const nextProposal: NoteProposal = {
    ...current,
    version: current.version + 1,
    status: 'accepted',
    resolvedBy: params.actorId,
    appliedBlockRevision: redoneRevision,
  };
  await host.storage.set(noteKey(note.documentId), nextNote);
  await host.storage.set(
    proposalKey(note.documentId, current.id),
    nextProposal
  );
  return { note: nextNote, proposal: nextProposal };
}

export async function deleteAllNotesData(host: Host): Promise<number> {
  const noteKeys = await host.storage.list({ prefix: 'note/' });
  const propKeys = await host.storage.list({ prefix: 'proposal/' });
  const all = [...noteKeys, ...propKeys];
  for (const key of all) {
    await host.storage.delete(key);
  }
  return all.length;
}
