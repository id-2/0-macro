// Client model for `rox.external-taskboard` (B19): list & kanban views,
// filtering, column moves, sync state, account-fingerprint purge on switch,
// and delete-data.

import type { Host } from '@rox-one/extension-sdk';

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

export interface BoardFilters {
  readonly query: string;
  readonly label: string;
  readonly assignee: string;
}

export const STATUS_CATEGORIES: readonly StatusCategory[] = [
  'backlog',
  'todo',
  'in_progress',
  'in_review',
  'done',
];

const CATEGORY_STATUS_IDS: Record<StatusCategory, string> = {
  backlog: 'Backlog',
  todo: 'Todo',
  in_progress: 'In Progress',
  in_review: 'In Review',
  done: 'Done',
};

export function isStatusCategory(value: string): value is StatusCategory {
  return (STATUS_CATEGORIES as readonly string[]).includes(value);
}

export function safeHttpsUrl(raw: unknown): string | undefined {
  if (typeof raw !== 'string') return undefined;
  const trimmed = raw.trim();
  if (!trimmed.startsWith('https://')) return undefined;
  try {
    const parsed = new URL(trimmed);
    return parsed.protocol === 'https:' ? parsed.toString() : undefined;
  } catch {
    return undefined;
  }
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

export function collectBoardFacets(items: readonly ExternalWorkItem[]): {
  labels: string[];
  assignees: string[];
} {
  const labels = new Set<string>();
  const assignees = new Set<string>();
  for (const item of items) {
    for (const label of item.labels) {
      if (label.trim()) labels.add(label);
    }
    if (item.assignee?.trim()) assignees.add(item.assignee);
  }
  return {
    labels: [...labels].sort(),
    assignees: [...assignees].sort(),
  };
}

export function filterBoardItems(
  items: readonly ExternalWorkItem[],
  filters: BoardFilters
): ExternalWorkItem[] {
  const q = filters.query.trim().toLowerCase();
  return items.filter((item) => {
    if (filters.label && !item.labels.includes(filters.label)) return false;
    if (filters.assignee && item.assignee !== filters.assignee) return false;
    if (
      q.length > 0 &&
      !item.externalId.toLowerCase().includes(q) &&
      !item.title.toLowerCase().includes(q)
    ) {
      return false;
    }
    return true;
  });
}

export async function moveItemCategory(
  host: Host,
  projectId: string,
  externalId: string,
  toCategory: StatusCategory
): Promise<ExternalWorkItem[]> {
  const key = `items/${projectId}`;
  const stored = await host.storage.get<ExternalWorkItem[]>(key);
  const current = Array.isArray(stored?.value) ? stored.value : [];
  let changed = false;
  const next = current.map((item) => {
    if (item.externalId !== externalId || item.statusCategory === toCategory) {
      return item;
    }
    changed = true;
    return {
      ...item,
      statusCategory: toCategory,
      statusId: CATEGORY_STATUS_IDS[toCategory],
    };
  });
  if (changed) {
    await host.storage.set(key, next);
  }
  return next;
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
