// Pure helpers and shared client-side worktree provider coordinator for rox.git-worktrees (D06)
// and rox.gitlab-merge-requests (D07).
// Adapted from deepseek-ai/deepseek-harness (commit da0d9842537f4ce472691d53ad9467eaa5a0b0a8,
// MIT, Copyright (c) 2026 DeepSeek).

import type { Host } from '@macro-inc/extension-sdk';

export interface WorktreeCardData {
  readonly path: string;
  readonly branch?: string;
  readonly baseCommit?: string;
  readonly repositoryRoot: string;
  readonly created: boolean;
}

const VALID_WORKTREE_NAME = /^[A-Za-z0-9._-]+$/;

export function isValidWorktreeName(name: string): boolean {
  if (name.length === 0 || name.length > 80) return false;
  if (name.startsWith('-') || name.endsWith('.') || name.includes('..'))
    return false;
  return VALID_WORKTREE_NAME.test(name);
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
