// Core proposal model for `rox.shared-notes`.
// Adapted proposal state machine (pending/accepted/rejected/undone + expectedVersion)
// from get-bb/bb plugins/docs (MIT, Copyright (c) 2026 Michael Yong).
// Extended for multi-block independent proposals, concurrent multi-user acceptance,
// conflict-safe revision checks, unified diff generation, and selective undo/redo.

import type { Host } from '@rox-one/extension-sdk';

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

export interface DiffViewFileDescriptor {
  readonly path: string;
  readonly kind: 'modified';
  readonly additions: number;
  readonly deletions: number;
  readonly binary: false;
  readonly patchOmitted: false;
}

function isRevisionMismatch(err: unknown): boolean {
  return (
    typeof err === 'object' &&
    err !== null &&
    'code' in err &&
    (err as { code?: unknown }).code === 'invalid_input'
  );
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

export function buildProposalDiff(
  documentId: string,
  blockId: string,
  before: string,
  after: string
): { file: DiffViewFileDescriptor; patch: string } {
  const path = `${documentId}/${blockId}.md`;
  const lines = computeBlockDiff(before, after);
  const oldCount = before === '' ? 0 : before.split('\n').length;
  const newCount = after === '' ? 0 : after.split('\n').length;
  let additions = 0;
  let deletions = 0;
  const body = lines.map((line) => {
    if (line.kind === 'added') {
      additions += 1;
      return `+${line.text}`;
    }
    if (line.kind === 'removed') {
      deletions += 1;
      return `-${line.text}`;
    }
    return ` ${line.text}`;
  });
  const patch = [
    `diff --git a/${path} b/${path}`,
    `--- a/${path}`,
    `+++ b/${path}`,
    `@@ -1,${oldCount} +1,${newCount} @@`,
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

export function noteToMarkdown(note: SharedNote): string {
  const heading = `# ${note.title}`;
  if (note.blocks.length === 0) return heading;
  return [heading, ...note.blocks.map((block) => block.text)].join('\n\n');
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
  note: SharedNote,
  options?: { ifRevision?: number }
): Promise<SharedNote> {
  try {
    await host.storage.set(noteKey(note.documentId), note, options);
  } catch (err) {
    if (isRevisionMismatch(err)) {
      throw new SharedNoteError(
        'version_conflict',
        'Note changed concurrently while saving'
      );
    }
    throw err;
  }
  return note;
}

export async function loadNote(
  host: Host,
  documentId: string
): Promise<SharedNote | undefined> {
  const entry = await host.storage.get<SharedNote>(noteKey(documentId));
  return entry?.value;
}

export async function updateNoteBlock(
  host: Host,
  documentId: string,
  blockId: string,
  nextText: string,
  expectedNoteRevision: number
): Promise<SharedNote> {
  const stored = await host.storage.get<SharedNote>(noteKey(documentId));
  if (!stored?.value) {
    throw new SharedNoteError(
      'document_not_found',
      `Document ${documentId} not found`
    );
  }
  const note = stored.value;
  if (note.revision !== expectedNoteRevision) {
    throw new SharedNoteError(
      'version_conflict',
      `Expected note revision ${expectedNoteRevision}, actual ${note.revision}`
    );
  }
  const blockIndex = note.blocks.findIndex((b) => b.id === blockId);
  if (blockIndex < 0) {
    throw new SharedNoteError(
      'document_not_found',
      `Block ${blockId} not found`
    );
  }
  const nextNote: SharedNote = {
    ...note,
    revision: note.revision + 1,
    blocks: note.blocks.map((block, idx) =>
      idx === blockIndex
        ? {
            ...block,
            text: nextText,
            revision: block.revision + 1,
            lastProposalId: undefined,
          }
        : block
    ),
  };
  await saveNote(host, nextNote, { ifRevision: stored.revision });
  return nextNote;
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
    params.baseRevision !== block.revision
  ) {
    throw new SharedNoteError(
      'proposal_stale',
      'Base revision does not match current block revision'
    );
  }
  const key = proposalKey(params.documentId, params.proposalId);
  const existing = await host.storage.get<NoteProposal>(key);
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
  try {
    await host.storage.set(key, proposal, { ifRevision: 0 });
  } catch (err) {
    if (isRevisionMismatch(err)) {
      throw new SharedNoteError(
        'version_conflict',
        'Concurrent write detected while creating proposal'
      );
    }
    throw err;
  }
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
  const nKey = noteKey(params.documentId);
  const noteStored = await host.storage.get<SharedNote>(nKey);
  if (!noteStored?.value) {
    throw new SharedNoteError(
      'document_not_found',
      `Document ${params.documentId} not found`
    );
  }
  const note = noteStored.value;
  const pKey = proposalKey(params.documentId, params.proposalId);
  const stored = await host.storage.get<NoteProposal>(pKey);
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

  let nextNote = note;
  let noteChanged = false;
  let nextProposal: NoteProposal;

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
    nextNote = {
      ...note,
      revision: note.revision + 1,
      blocks: note.blocks.map((b, i) =>
        i === blockIndex
          ? {
              ...b,
              text: current.proposedText,
              revision: nextBlockRevision,
              lastProposalId: current.id,
            }
          : b
      ),
    };
    noteChanged = true;
    nextProposal = {
      ...current,
      version: current.version + 1,
      status: 'accepted',
      resolvedBy: params.actorId,
      appliedBlockRevision: nextBlockRevision,
    };
  } else if (params.action === 'reject') {
    if (current.status !== 'pending') {
      throw new SharedNoteError(
        'proposal_not_pending',
        'Proposal is not pending'
      );
    }
    nextProposal = {
      ...current,
      version: current.version + 1,
      status: 'rejected',
      resolvedBy: params.actorId,
    };
  } else if (params.action === 'undo') {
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
    nextNote = {
      ...note,
      revision: note.revision + 1,
      blocks: note.blocks.map((b, i) =>
        i === blockIndex
          ? {
              ...b,
              text: current.baseBlockText,
              revision: revertedRevision,
              lastProposalId: undefined,
            }
          : b
      ),
    };
    noteChanged = true;
    nextProposal = {
      ...current,
      version: current.version + 1,
      status: 'undone',
      resolvedBy: params.actorId,
      appliedBlockRevision: revertedRevision,
    };
  } else {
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
    nextNote = {
      ...note,
      revision: note.revision + 1,
      blocks: note.blocks.map((b, i) =>
        i === blockIndex
          ? {
              ...b,
              text: current.proposedText,
              revision: redoneRevision,
              lastProposalId: current.id,
            }
          : b
      ),
    };
    noteChanged = true;
    nextProposal = {
      ...current,
      version: current.version + 1,
      status: 'accepted',
      resolvedBy: params.actorId,
      appliedBlockRevision: redoneRevision,
    };
  }

  try {
    if (noteChanged) {
      const noteWrite = await host.storage.set(nKey, nextNote, {
        ifRevision: noteStored.revision,
      });
      try {
        await host.storage.set(pKey, nextProposal, {
          ifRevision: stored.revision,
        });
      } catch (propErr) {
        // Best-effort rollback of the note write when proposal CAS fails.
        await host.storage
          .set(nKey, note, { ifRevision: noteWrite.revision })
          .catch(() => {});
        throw propErr;
      }
    } else {
      await host.storage.set(pKey, nextProposal, {
        ifRevision: stored.revision,
      });
    }
  } catch (err) {
    if (isRevisionMismatch(err)) {
      throw new SharedNoteError(
        'version_conflict',
        'Note or proposal changed concurrently'
      );
    }
    throw err;
  }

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
