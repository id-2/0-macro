export const SHARED_WORKTREE_KEY = 'shared-worktree/state';

export type ShareStatus = 'active' | 'revoked';

export interface PeerFileChange {
  readonly path: string;
  readonly peerId: string;
  readonly peerName: string;
  readonly startLine: number;
  readonly endLine: number;
  readonly updatedAt: string;
}

export interface FileConflict {
  readonly path: string;
  readonly peers: string[];
  readonly startLine: number;
  readonly endLine: number;
}

export interface WorktreeCheckpoint {
  readonly id: string;
  readonly label: string;
  readonly createdAt: string;
  readonly fileCount: number;
}

export interface SharedWorktreeAuditEntry {
  readonly action: 'enable' | 'rotate' | 'revoke' | 'sync' | 'rewind';
  readonly at: string;
  readonly fingerprint?: string;
  readonly detail: string;
}

export interface SharedWorktreeState {
  readonly status: ShareStatus;
  readonly joinFingerprint: string;
  readonly changes: readonly PeerFileChange[];
  readonly checkpoints: readonly WorktreeCheckpoint[];
  readonly audit: readonly SharedWorktreeAuditEntry[];
}

/**
 * Produces a non-reversible redacted fingerprint for audit records so raw join
 * tokens are never stored or logged.
 */
export function redactJoinCode(rawCode: string): string {
  const input = rawCode.trim();
  let hash = 0x811c9dc5;
  for (let i = 0; i < input.length; i += 1) {
    hash ^= input.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return `code-${hash.toString(16).padStart(8, '0')}`;
}

export function normalizeAttributedPath(path: string): string | null {
  const trimmed = path.trim().replaceAll('\\', '/');
  if (!trimmed || trimmed.includes('\0') || trimmed.includes('..')) return null;
  if (trimmed.startsWith('/')) return null;
  return trimmed;
}

export function detectPeerConflicts(
  changes: readonly PeerFileChange[]
): FileConflict[] {
  const byPath = new Map<string, PeerFileChange[]>();
  for (const change of changes) {
    const normalized = normalizeAttributedPath(change.path);
    if (!normalized) continue;
    const list = byPath.get(normalized) ?? [];
    list.push({ ...change, path: normalized });
    byPath.set(normalized, list);
  }

  const conflicts: FileConflict[] = [];
  for (const [path, list] of byPath.entries()) {
    for (let i = 0; i < list.length; i += 1) {
      for (let j = i + 1; j < list.length; j += 1) {
        const a = list[i];
        const b = list[j];
        if (a.peerId === b.peerId) continue;
        const overlapStart = Math.max(a.startLine, b.startLine);
        const overlapEnd = Math.min(a.endLine, b.endLine);
        if (overlapStart <= overlapEnd) {
          conflicts.push({
            path,
            peers: [a.peerName, b.peerName],
            startLine: overlapStart,
            endLine: overlapEnd,
          });
        }
      }
    }
  }
  return conflicts;
}

export function createRedactedAudit(
  action: SharedWorktreeAuditEntry['action'],
  detail: string,
  rawJoinCode?: string
): SharedWorktreeAuditEntry {
  return {
    action,
    at: new Date().toISOString(),
    fingerprint: rawJoinCode ? redactJoinCode(rawJoinCode) : undefined,
    detail: rawJoinCode ? detail.replaceAll(rawJoinCode, '[redacted]') : detail,
  };
}

export function emptySharedWorktreeState(): SharedWorktreeState {
  return {
    status: 'revoked',
    joinFingerprint: 'code-00000000',
    changes: [],
    checkpoints: [],
    audit: [],
  };
}
