// Web collaboration model for `rox.agent.session-collab` (D14):
// view-only / limited-write shares, independent fork switch, immediate revocation,
// audit log, and delete-data cleanup.

import type { Host } from '@macro-inc/extension-sdk';
import {
  closeViewerStream,
  publishRefresh,
  registerViewerStream,
} from './refresh';

export const SHARES_PREFIX = 'shares/';
export const AUDIT_PREFIX = 'audit/';
export const FORKS_PREFIX = 'forks/';

export type AccessTier = 'view' | 'write';

export interface ShareGrant {
  readonly sessionId: string;
  readonly ownerUserId: string;
  readonly granteeUserId: string;
  readonly tier: AccessTier;
  readonly allowFork: boolean;
  readonly grantedAt: number;
  readonly expiresAt?: number;
  readonly revokedAt?: number;
}

export type AuditAction =
  | 'grant'
  | 'tier-change'
  | 'revoke'
  | 'prompt-accepted'
  | 'prompt-refused'
  | 'fork'
  | 'fork-refused'
  | 'reentry-refused';

export interface AuditRow {
  readonly seq: number;
  readonly sessionId: string;
  readonly actorUserId: string;
  readonly targetUserId: string;
  readonly action: AuditAction;
  readonly tier?: AccessTier;
  readonly timestamp: number;
}

export class CollabRefusalError extends Error {
  constructor(
    readonly reason:
      | 'write_refused'
      | 'fork_refused'
      | 'revoked'
      | 'share_expired'
      | 'share_not_found'
      | 'not_owner',
    message: string
  ) {
    super(message);
    this.name = 'CollabRefusalError';
  }
}

const shareKey = (sessionId: string, userId: string) =>
  `${SHARES_PREFIX}${sessionId}/${userId}`;
const auditPrefix = (sessionId: string) => `${AUDIT_PREFIX}${sessionId}/`;
const forkKey = (userId: string, sessionId: string, opId: string) =>
  `${FORKS_PREFIX}${userId}/${sessionId}/${opId}`;

export async function appendAudit(
  host: Host,
  sessionId: string,
  actorUserId: string,
  targetUserId: string,
  action: AuditAction,
  tier?: AccessTier
): Promise<AuditRow> {
  const existing = await host.storage.list({
    prefix: auditPrefix(sessionId),
    limit: 1000,
  });
  const seq = existing.length + 1;
  const row: AuditRow = {
    seq,
    sessionId,
    actorUserId,
    targetUserId,
    action,
    tier,
    timestamp: Math.floor(Date.now() / 1000),
  };
  await host.storage.set(
    `${auditPrefix(sessionId)}${String(seq).padStart(6, '0')}`,
    row
  );
  return row;
}

export async function listAudit(
  host: Host,
  sessionId: string
): Promise<readonly AuditRow[]> {
  const keys = await host.storage.list({
    prefix: auditPrefix(sessionId),
    limit: 1000,
  });
  const rows: AuditRow[] = [];
  for (const key of keys) {
    const entry = await host.storage.get<AuditRow>(key);
    if (entry?.value) rows.push(entry.value);
  }
  return rows.sort((a, b) => a.seq - b.seq);
}

export async function listShares(
  host: Host,
  sessionId: string
): Promise<readonly ShareGrant[]> {
  const keys = await host.storage.list({
    prefix: `${SHARES_PREFIX}${sessionId}/`,
    limit: 200,
  });
  const out: ShareGrant[] = [];
  for (const key of keys) {
    const entry = await host.storage.get<ShareGrant>(key);
    if (entry?.value) out.push(entry.value);
  }
  return out.sort((a, b) => a.granteeUserId.localeCompare(b.granteeUserId));
}

export async function grantShare(
  host: Host,
  params: {
    sessionId: string;
    ownerUserId: string;
    granteeUserId: string;
    tier: AccessTier;
    allowFork: boolean;
    ttlHours?: number;
  }
): Promise<ShareGrant> {
  const now = Math.floor(Date.now() / 1000);
  const ttl =
    params.ttlHours ?? host.settings.get<number>('share-ttl-hours') ?? 0;
  const grant: ShareGrant = {
    sessionId: params.sessionId,
    ownerUserId: params.ownerUserId,
    granteeUserId: params.granteeUserId,
    tier: params.tier,
    allowFork: params.allowFork,
    grantedAt: now,
    expiresAt: ttl > 0 ? now + ttl * 3600 : undefined,
  };
  await host.storage.set(
    shareKey(params.sessionId, params.granteeUserId),
    grant
  );
  await appendAudit(
    host,
    params.sessionId,
    params.ownerUserId,
    params.granteeUserId,
    'grant',
    params.tier
  );
  publishRefresh(params.sessionId);
  return grant;
}

export async function revokeShare(
  host: Host,
  sessionId: string,
  ownerUserId: string,
  granteeUserId: string
): Promise<boolean> {
  const entry = await host.storage.get<ShareGrant>(
    shareKey(sessionId, granteeUserId)
  );
  if (!entry?.value)
    throw new CollabRefusalError('share_not_found', 'Share not found');
  if (entry.value.ownerUserId !== ownerUserId) {
    throw new CollabRefusalError('not_owner', 'Only owner can revoke');
  }
  const revoked: ShareGrant = {
    ...entry.value,
    revokedAt: Math.floor(Date.now() / 1000),
  };
  await host.storage.set(shareKey(sessionId, granteeUserId), revoked);
  const closed = closeViewerStream(sessionId, granteeUserId);
  await appendAudit(
    host,
    sessionId,
    ownerUserId,
    granteeUserId,
    'revoke',
    revoked.tier
  );
  publishRefresh(sessionId);
  return closed;
}

function assertActive(
  grant: ShareGrant | undefined,
  nowSecs: number
): ShareGrant {
  if (!grant)
    throw new CollabRefusalError('share_not_found', 'No share exists');
  if (grant.revokedAt !== undefined)
    throw new CollabRefusalError('revoked', 'Access revoked');
  if (grant.expiresAt !== undefined && nowSecs >= grant.expiresAt) {
    throw new CollabRefusalError('share_expired', 'Share expired');
  }
  return grant;
}

export async function openShared(
  host: Host,
  sessionId: string,
  viewerUserId: string
): Promise<ShareGrant> {
  const entry = await host.storage.get<ShareGrant>(
    shareKey(sessionId, viewerUserId)
  );
  const now = Math.floor(Date.now() / 1000);
  try {
    const valid = assertActive(entry?.value, now);
    await host.data.sessions.get(sessionId);
    registerViewerStream(sessionId, viewerUserId);
    return valid;
  } catch (err) {
    if (
      err instanceof CollabRefusalError &&
      (err.reason === 'revoked' || err.reason === 'share_expired')
    ) {
      await appendAudit(
        host,
        sessionId,
        viewerUserId,
        viewerUserId,
        'reentry-refused',
        entry?.value?.tier
      );
    }
    throw err;
  }
}

export async function submitSharedPrompt(
  host: Host,
  sessionId: string,
  actorUserId: string,
  prompt: string,
  turn = 1
): Promise<void> {
  const entry = await host.storage.get<ShareGrant>(
    shareKey(sessionId, actorUserId)
  );
  const now = Math.floor(Date.now() / 1000);
  try {
    const valid = assertActive(entry?.value, now);
    if (valid.tier !== 'write') {
      throw new CollabRefusalError('write_refused', 'This share is view only');
    }
    await host.data.sessions.submit({
      sessionId,
      turn,
      cardId: `collab-prompt-${actorUserId}-${turn}`,
      value: { prompt },
    });
    await appendAudit(
      host,
      sessionId,
      actorUserId,
      actorUserId,
      'prompt-accepted',
      valid.tier
    );
  } catch (err) {
    if (err instanceof CollabRefusalError) {
      await appendAudit(
        host,
        sessionId,
        actorUserId,
        actorUserId,
        'prompt-refused',
        entry?.value?.tier
      );
    }
    throw err;
  }
}

export async function forkSharedSession(
  host: Host,
  sessionId: string,
  actorUserId: string,
  operationId: string
): Promise<{ childSessionId: string; replayed: boolean }> {
  const entry = await host.storage.get<ShareGrant>(
    shareKey(sessionId, actorUserId)
  );
  const now = Math.floor(Date.now() / 1000);
  let valid: ShareGrant;
  try {
    valid = assertActive(entry?.value, now);
    if (!valid.allowFork) {
      throw new CollabRefusalError(
        'fork_refused',
        'Owner did not allow copies'
      );
    }
  } catch (err) {
    if (err instanceof CollabRefusalError) {
      await appendAudit(
        host,
        sessionId,
        actorUserId,
        actorUserId,
        'fork-refused',
        entry?.value?.tier
      );
    }
    throw err;
  }

  const key = forkKey(actorUserId, sessionId, operationId);
  const existing = await host.storage.get<{ childSessionId: string }>(key);
  if (existing?.value) {
    return { childSessionId: existing.value.childSessionId, replayed: true };
  }

  const created = await host.data.sessions.start({
    agentId: 'session-collab-fork',
    instructions: `fork:${sessionId}`,
    idempotencyKey: `rox.agent.session-collab:fork:${actorUserId}:${sessionId}:${operationId}`,
  });
  await host.storage.set(key, { childSessionId: created.ref.id });
  await appendAudit(
    host,
    sessionId,
    actorUserId,
    actorUserId,
    'fork',
    valid.tier
  );
  return { childSessionId: created.ref.id, replayed: false };
}

/** Removes all package storage keys on delete-data; base sharing & created fork copies stay intact. */
export async function deleteExtensionData(host: Host): Promise<number> {
  let removed = 0;
  for (const prefix of [SHARES_PREFIX, AUDIT_PREFIX, FORKS_PREFIX]) {
    const keys = await host.storage.list({ prefix, limit: 1000 });
    for (const key of keys) {
      await host.storage.delete(key);
      removed += 1;
    }
  }
  return removed;
}
