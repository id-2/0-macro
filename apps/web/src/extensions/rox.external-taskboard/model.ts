// Client model for `rox.external-taskboard` (B19): list & kanban views,
// sync state, account-fingerprint purge on switch, and delete-data.

import type { Host } from '@macro-inc/extension-sdk';

export type TrackerKind = 'github' | 'gitlab' | 'gitea' | 'linear' | 'jira';
export type StatusCategory =
  | 'backlog'
  | 'todo'
  | 'in_progress'
  | 'in_review'
  | 'done';
export type SyncStatus =
  | 'idle'
  | 'syncing'
  | 'ok'
  | 'partial'
  | 'error'
  | 'stale';

export interface ExternalWorkItem {
  readonly projectId: string;
  readonly source: TrackerKind;
  readonly externalId: string;
  readonly title: string;
  readonly statusId: string;
  readonly statusCategory: StatusCategory;
  readonly assignee?: string;
  readonly labels: readonly string[];
  readonly url: string;
  readonly accountFingerprint: string;
}

export interface SyncStateView {
  readonly projectId: string;
  readonly source: TrackerKind;
  readonly status: SyncStatus;
  readonly pagesDone: number;
  readonly itemsLoaded: number;
  readonly lastErrorCode?: string;
  readonly accountFingerprint: string;
}

export function groupKanban(
  items: readonly ExternalWorkItem[]
): Record<StatusCategory, ExternalWorkItem[]> {
  const columns: Record<StatusCategory, ExternalWorkItem[]> = {
    backlog: [],
    todo: [],
    in_progress: [],
    in_review: [],
    done: [],
  };
  for (const item of items) {
    columns[item.statusCategory].push(item);
  }
  return columns;
}

export async function switchAccountPurge(
  host: Host,
  projectId: string,
  newAccountFingerprint: string
): Promise<number> {
  const key = `items/${projectId}`;
  const stored = await host.storage.get<ExternalWorkItem[]>(key);
  if (!stored?.value || !Array.isArray(stored.value)) return 0;
  const kept = stored.value.filter(
    (row) => row.accountFingerprint === newAccountFingerprint
  );
  const removed = stored.value.length - kept.length;
  if (removed > 0) {
    await host.storage.set(key, kept);
  }
  return removed;
}

export async function loadCachedBoard(
  host: Host,
  projectId: string
): Promise<{ items: ExternalWorkItem[]; syncState?: SyncStateView }> {
  const items =
    (await host.storage.get<ExternalWorkItem[]>(`items/${projectId}`))?.value ??
    [];
  const syncState = (await host.storage.get<SyncStateView>(`sync/${projectId}`))
    ?.value;
  return { items, syncState };
}

export async function deleteAllTaskboardData(host: Host): Promise<number> {
  const keys = await host.storage.list();
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
