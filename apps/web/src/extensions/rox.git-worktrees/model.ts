// Pure helpers, warm pool state, and shared client-side worktree provider
// coordinator for rox.git-worktrees (D06) and rox.gitlab-merge-requests (D07).
// Adapted from deepseek-ai/deepseek-harness (commit da0d9842537f4ce472691d53ad9467eaa5a0b0a8,
// MIT, Copyright (c) 2026 DeepSeek).

import type { Host } from '@rox-one/extension-sdk';

export const WORKTREE_POOL_KEY = 'worktree/pool';

export interface WorktreeCardData {
  readonly path: string;
  readonly branch?: string;
  readonly baseCommit?: string;
  readonly repositoryRoot: string;
  readonly created: boolean;
}

/** Matches roxd Contract 17.5 `WorktreeEntry`. */
export interface WorktreeEntry {
  readonly path: string;
  readonly head: string;
  readonly branch?: string;
}

/** Matches roxd Contract 17.5 `WorktreeRequest`. */
export type WorktreeLeaseRequest =
  | {
      readonly op: 'create';
      readonly repoRoot: string;
      readonly name: string;
      readonly baseRef: string;
    }
  | { readonly op: 'list'; readonly repoRoot: string }
  | { readonly op: 'remove'; readonly force: boolean };

/** Matches roxd Contract 17.5 `WorktreeResponse`. */
export type WorktreeLeaseResponse =
  | { readonly result: 'created'; readonly path: string; readonly head: string }
  | { readonly result: 'listed'; readonly worktrees: readonly WorktreeEntry[] }
  | { readonly result: 'removed' };

export type WorktreePoolStatus = 'warm' | 'active' | 'dirty' | 'prunable';

export interface WorktreePoolEntry {
  readonly name: string;
  readonly path: string;
  readonly head: string;
  readonly branch?: string;
  readonly baseRef?: string;
  readonly repositoryRoot: string;
  readonly status: WorktreePoolStatus;
  readonly activeSessionId?: string;
  readonly createdAtMs: number;
}

export type PrunePoolResult =
  | { readonly ok: true; readonly pool: WorktreePoolEntry[] }
  | {
      readonly ok: false;
      readonly errorKey: 'error_not_found' | 'error_dirty_worktree';
    };

const VALID_WORKTREE_NAME = /^[A-Za-z0-9._-]+$/;
const VALID_ROXD_SLUG = /^[a-z0-9][a-z0-9-]{0,62}$/;

export function isValidWorktreeName(name: string): boolean {
  if (name.length === 0 || name.length > 80) return false;
  if (name.startsWith('-') || name.endsWith('.') || name.includes('..'))
    return false;
  return VALID_WORKTREE_NAME.test(name);
}

/** Validates Contract 17.5 worktree slug: `^[a-z0-9][a-z0-9-]{0,62}$`. */
export function isValidWorktreeSlug(name: string): boolean {
  return VALID_ROXD_SLUG.test(name);
}

/** Rejects option injection and range/refspec metacharacters in `baseRef`. */
export function isValidBaseRef(baseRef: string): boolean {
  if (baseRef.length === 0 || baseRef.length > 256) return false;
  if (baseRef.startsWith('-') || baseRef.includes('..')) return false;
  for (let i = 0; i < baseRef.length; i += 1) {
    const code = baseRef.charCodeAt(i);
    if (code <= 0x20 || code >= 0x7f) return false;
    const ch = baseRef[i];
    if (ch === '~' || ch === '^' || ch === ':') return false;
  }
  return true;
}

export function addWorktreeToPool(
  pool: readonly WorktreePoolEntry[],
  entry: WorktreePoolEntry
): WorktreePoolEntry[] {
  const existing = pool.findIndex((item) => item.name === entry.name);
  if (existing >= 0) {
    const next = [...pool];
    next[existing] = entry;
    return next;
  }
  return [...pool, entry];
}

export function switchActiveWorktree(
  pool: readonly WorktreePoolEntry[],
  name: string,
  sessionId: string
): WorktreePoolEntry[] {
  return pool.map((item) => {
    if (item.name === name) {
      return {
        ...item,
        status: item.status === 'dirty' ? 'dirty' : 'active',
        activeSessionId: sessionId,
      };
    }
    if (item.activeSessionId === sessionId) {
      return {
        ...item,
        status: item.status === 'dirty' ? 'dirty' : 'warm',
        activeSessionId: undefined,
      };
    }
    return item;
  });
}

/** Refuses dirty worktrees to match roxd non-force removal contract. */
export function pruneWorktreeFromPool(
  pool: readonly WorktreePoolEntry[],
  name: string
): PrunePoolResult {
  const target = pool.find((item) => item.name === name);
  if (!target) return { ok: false, errorKey: 'error_not_found' };
  if (target.status === 'dirty') {
    return { ok: false, errorKey: 'error_dirty_worktree' };
  }
  return {
    ok: true,
    pool: pool.filter((item) => item.name !== name),
  };
}

export async function loadWorktreePool(
  host: Host
): Promise<WorktreePoolEntry[]> {
  const entry = await host.storage.get<WorktreePoolEntry[]>(WORKTREE_POOL_KEY);
  return Array.isArray(entry?.value) ? entry.value : [];
}

export async function saveWorktreePool(
  host: Host,
  pool: readonly WorktreePoolEntry[]
): Promise<void> {
  await host.storage.set(WORKTREE_POOL_KEY, [...pool]);
}

/**
 * Shared profile-scoped worktree provider registry used by both D06 (`rox.git-worktrees`)
 * and D07 (`rox.gitlab-merge-requests`) so at most ONE `git-worktree` provider is active
 * per profile.
 */
class SharedClientWorktreeRegistry {
  private readonly ownersByProfile = new Map<string, Set<string>>();

  acquire(profileId: string, packageId: string): number {
    let owners = this.ownersByProfile.get(profileId);
    if (!owners) {
      owners = new Set<string>();
      this.ownersByProfile.set(profileId, owners);
    }
    owners.add(packageId);
    return this.providerCount(profileId);
  }

  release(profileId: string, packageId: string): number {
    const owners = this.ownersByProfile.get(profileId);
    if (!owners) return 0;
    owners.delete(packageId);
    if (owners.size === 0) {
      this.ownersByProfile.delete(profileId);
    }
    return this.providerCount(profileId);
  }

  providerCount(profileId: string): number {
    return this.ownersByProfile.has(profileId) ? 1 : 0;
  }

  ownerCount(profileId: string): number {
    return this.ownersByProfile.get(profileId)?.size ?? 0;
  }

  reset(): void {
    this.ownersByProfile.clear();
  }
}

export const sharedWorktreeRegistry = new SharedClientWorktreeRegistry();

export async function clearWorktreeData(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: 'worktree/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
}
