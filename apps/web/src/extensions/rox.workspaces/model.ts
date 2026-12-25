export const WORKSPACES_STORAGE_KEY = 'workspaces/repos';
export const ACTIVE_WORKSPACE_KEY = 'workspaces/active';

export type SyncDisposition =
  | 'fast_forward'
  | 'up_to_date'
  | 'skipped_dirty'
  | 'skipped_diverged'
  | 'skipped_detached'
  | 'blocked_permission';

export interface WorkspaceRepo {
  readonly id: string;
  readonly name: string;
  readonly group: string;
  readonly path: string;
  readonly branch: string;
  readonly detached?: boolean;
  readonly dirty: boolean;
  readonly ahead: number;
  readonly behind: number;
}

export interface SyncPreviewRow {
  readonly repoId: string;
  readonly name: string;
  readonly branch: string;
  readonly disposition: SyncDisposition;
}

export function isSafeWorkspacePath(path: string): boolean {
  if (!path || path.includes('\0')) return false;
  if (path.includes('..')) return false;
  return true;
}

export function listWorkspaceGroups(repos: readonly WorkspaceRepo[]): string[] {
  const unique = new Set<string>();
  for (const repo of repos) {
    if (repo.group.trim()) unique.add(repo.group);
  }
  return ['all', ...Array.from(unique).sort()];
}

export function filterWorkspaceRepos(
  repos: readonly WorkspaceRepo[],
  group: string,
  query: string
): WorkspaceRepo[] {
  const normalizedGroup = group.trim().toLowerCase();
  const normalizedQuery = query.trim().toLowerCase();
  return repos.filter((repo) => {
    if (
      normalizedGroup &&
      normalizedGroup !== 'all' &&
      repo.group.toLowerCase() !== normalizedGroup
    ) {
      return false;
    }
    if (!normalizedQuery) return true;
    return (
      repo.name.toLowerCase().includes(normalizedQuery) ||
      repo.branch.toLowerCase().includes(normalizedQuery) ||
      repo.path.toLowerCase().includes(normalizedQuery)
    );
  });
}

export function planSafeSync(
  repos: readonly WorkspaceRepo[],
  options: { readonly skipDirty: boolean; readonly canLaunch: boolean }
): SyncPreviewRow[] {
  return repos.map((repo) => {
    let disposition: SyncDisposition;
    if (!options.canLaunch) {
      disposition = 'blocked_permission';
    } else if (repo.detached) {
      disposition = 'skipped_detached';
    } else if (repo.dirty && options.skipDirty) {
      disposition = 'skipped_dirty';
    } else if (repo.ahead > 0 && repo.behind > 0) {
      disposition = 'skipped_diverged';
    } else if (repo.behind > 0) {
      disposition = 'fast_forward';
    } else {
      disposition = 'up_to_date';
    }
    return {
      repoId: repo.id,
      name: repo.name,
      branch: repo.branch,
      disposition,
    };
  });
}

export function dispositionLabelKey(disposition: SyncDisposition): string {
  switch (disposition) {
    case 'fast_forward':
      return 'sync_fast_forward';
    case 'up_to_date':
      return 'sync_up_to_date';
    case 'skipped_dirty':
      return 'sync_skipped_dirty';
    case 'skipped_diverged':
      return 'sync_skipped_diverged';
    case 'skipped_detached':
      return 'sync_skipped_detached';
    case 'blocked_permission':
      return 'sync_blocked_permission';
  }
}
