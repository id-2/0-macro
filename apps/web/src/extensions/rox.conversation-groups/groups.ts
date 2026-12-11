// Core sorting, grouping, collapsible sections, and per-item permission-checked
// bulk action engine for `rox.conversation-groups` (B08).

import type { Host } from '@macro-inc/extension-sdk';

export type SortMode = 'manual' | 'recent' | 'waiting-longest' | 'created';
export type GroupByMode = 'none' | 'status' | 'type' | 'custom';
export type BulkActionKind =
  | 'archive'
  | 'restore'
  | 'mark-read'
  | 'move-to-group';

export interface ConversationItem {
  readonly id: string;
  readonly title: string;
  readonly status: 'active' | 'waiting' | 'archived';
  readonly kind: 'agent' | 'channel';
  readonly updatedAtMs: number;
  readonly createdAtMs: number;
  readonly waitingSinceMs?: number;
  readonly unread: boolean;
  readonly editable: boolean;
}

export interface CustomGroup {
  readonly id: string;
  readonly title: string;
  readonly memberIds: readonly string[];
}

export interface PersistedGroupsState {
  readonly manualOrder: readonly string[];
  readonly customGroups: readonly CustomGroup[];
  readonly collapsedIds: readonly string[];
}

export interface GroupedSection {
  readonly id: string;
  readonly title: string;
  readonly collapsed: boolean;
  readonly items: readonly ConversationItem[];
}

export interface BulkItemOutcome {
  readonly id: string;
  readonly outcome: 'done' | 'refused' | 'unchanged';
  readonly reason?: 'no_permission' | 'already_in_state';
}

export interface BulkActionReport {
  readonly action: BulkActionKind;
  readonly done: readonly string[];
  readonly refused: readonly {
    readonly id: string;
    readonly reason: 'no_permission';
  }[];
  readonly unchanged: readonly string[];
  readonly items: readonly BulkItemOutcome[];
}

export interface BulkMutationAdapter {
  apply(
    item: ConversationItem,
    action: BulkActionKind,
    targetGroupId?: string
  ): Promise<'done' | 'refused' | 'unchanged'>;
}

const EMPTY_STATE: PersistedGroupsState = {
  manualOrder: [],
  customGroups: [],
  collapsedIds: [],
};

export function stateKey(profileId: string): string {
  return `groups-state/${profileId}`;
}

export async function loadGroupsState(
  host: Host
): Promise<PersistedGroupsState> {
  const entry = await host.storage.get<PersistedGroupsState>(
    stateKey(host.context.profileId)
  );
  return entry?.value ?? EMPTY_STATE;
}

export async function saveGroupsState(
  host: Host,
  state: PersistedGroupsState
): Promise<PersistedGroupsState> {
  await host.storage.set(stateKey(host.context.profileId), state);
  return state;
}

/** Moves `dragId` directly before `beforeId` (or to end when `beforeId` is null). */
export function reorderIds(
  current: readonly string[],
  allIds: readonly string[],
  dragId: string,
  beforeId: string | null
): string[] {
  const merged = [
    ...current.filter((id) => allIds.includes(id)),
    ...allIds.filter((id) => !current.includes(id)),
  ];
  const without = merged.filter((id) => id !== dragId);
  if (beforeId === null) {
    without.push(dragId);
    return without;
  }
  const idx = without.indexOf(beforeId);
  if (idx < 0) {
    without.push(dragId);
    return without;
  }
  without.splice(idx, 0, dragId);
  return without;
}

export function sortConversations(
  items: readonly ConversationItem[],
  sortMode: SortMode,
  manualOrder: readonly string[]
): ConversationItem[] {
  const copy = [...items];
  if (sortMode === 'manual') {
    const rank = new Map<string, number>();
    manualOrder.forEach((id, i) => rank.set(id, i));
    return copy.sort((a, b) => {
      const ra = rank.get(a.id) ?? Number.MAX_SAFE_INTEGER;
      const rb = rank.get(b.id) ?? Number.MAX_SAFE_INTEGER;
      if (ra !== rb) return ra - rb;
      return b.updatedAtMs - a.updatedAtMs;
    });
  }
  if (sortMode === 'recent') {
    return copy.sort((a, b) => b.updatedAtMs - a.updatedAtMs);
  }
  if (sortMode === 'waiting-longest') {
    return copy.sort((a, b) => {
      const wa = a.waitingSinceMs ?? Number.MAX_SAFE_INTEGER;
      const wb = b.waitingSinceMs ?? Number.MAX_SAFE_INTEGER;
      if (wa !== wb) return wa - wb;
      return b.updatedAtMs - a.updatedAtMs;
    });
  }
  return copy.sort((a, b) => b.createdAtMs - a.createdAtMs);
}

export function buildSections(
  items: readonly ConversationItem[],
  sortMode: SortMode,
  groupBy: GroupByMode,
  state: PersistedGroupsState
): GroupedSection[] {
  const sorted = sortConversations(items, sortMode, state.manualOrder);
  const collapsed = new Set(state.collapsedIds);

  if (groupBy === 'none') {
    return [
      {
        id: 'all',
        title: 'All',
        collapsed: collapsed.has('all'),
        items: sorted,
      },
    ];
  }
  if (groupBy === 'status') {
    const buckets = new Map<string, ConversationItem[]>();
    for (const item of sorted) {
      const list = buckets.get(item.status) ?? [];
      list.push(item);
      buckets.set(item.status, list);
    }
    return [...buckets.entries()].map(([status, bucket]) => ({
      id: `status:${status}`,
      title: status,
      collapsed: collapsed.has(`status:${status}`),
      items: bucket,
    }));
  }
  if (groupBy === 'type') {
    const buckets = new Map<string, ConversationItem[]>();
    for (const item of sorted) {
      const list = buckets.get(item.kind) ?? [];
      list.push(item);
      buckets.set(item.kind, list);
    }
    return [...buckets.entries()].map(([kind, bucket]) => ({
      id: `type:${kind}`,
      title: kind,
      collapsed: collapsed.has(`type:${kind}`),
      items: bucket,
    }));
  }

  // custom groups
  const assigned = new Set<string>();
  const sections: GroupedSection[] = [];
  for (const group of state.customGroups) {
    const memberSet = new Set(group.memberIds);
    const groupItems = sorted.filter((item) => memberSet.has(item.id));
    for (const item of groupItems) assigned.add(item.id);
    sections.push({
      id: `custom:${group.id}`,
      title: group.title,
      collapsed: collapsed.has(`custom:${group.id}`),
      items: groupItems,
    });
  }
  const rest = sorted.filter((item) => !assigned.has(item.id));
  if (rest.length > 0) {
    sections.push({
      id: 'custom:ungrouped',
      title: 'Ungrouped',
      collapsed: collapsed.has('custom:ungrouped'),
      items: rest,
    });
  }
  return sections;
}

export function pruneDeletedIds(
  state: PersistedGroupsState,
  existingIds: ReadonlySet<string>
): PersistedGroupsState {
  return {
    manualOrder: state.manualOrder.filter((id) => existingIds.has(id)),
    customGroups: state.customGroups.map((g) => ({
      ...g,
      memberIds: g.memberIds.filter((id) => existingIds.has(id)),
    })),
    collapsedIds: [...state.collapsedIds],
  };
}

export function createDefaultBulkAdapter(): BulkMutationAdapter {
  return {
    async apply(item, action) {
      if (!item.editable) return 'refused';
      if (action === 'archive') {
        return item.status === 'archived' ? 'unchanged' : 'done';
      }
      if (action === 'restore') {
        return item.status !== 'archived' ? 'unchanged' : 'done';
      }
      if (action === 'mark-read') {
        return !item.unread ? 'unchanged' : 'done';
      }
      return 'done';
    },
  };
}

/**
 * Executes a bulk action across a heterogeneous selection, checking permissions per item.
 * Unauthorized items are refused without mutating them; items already in target state are unchanged.
 */
export async function executeBulkAction(
  host: Host,
  items: readonly ConversationItem[],
  action: BulkActionKind,
  adapter: BulkMutationAdapter = createDefaultBulkAdapter(),
  targetGroupId?: string
): Promise<BulkActionReport> {
  const hasWrite = host.permissions.has('sessions.write');
  const done: string[] = [];
  const refused: { id: string; reason: 'no_permission' }[] = [];
  const unchanged: string[] = [];
  const outcomes: BulkItemOutcome[] = [];

  for (const item of items) {
    if (!hasWrite) {
      refused.push({ id: item.id, reason: 'no_permission' });
      outcomes.push({
        id: item.id,
        outcome: 'refused',
        reason: 'no_permission',
      });
      continue;
    }
    const res = await adapter.apply(item, action, targetGroupId);
    if (res === 'done') {
      done.push(item.id);
      outcomes.push({ id: item.id, outcome: 'done' });
    } else if (res === 'refused') {
      refused.push({ id: item.id, reason: 'no_permission' });
      outcomes.push({
        id: item.id,
        outcome: 'refused',
        reason: 'no_permission',
      });
    } else {
      unchanged.push(item.id);
      outcomes.push({
        id: item.id,
        outcome: 'unchanged',
        reason: 'already_in_state',
      });
    }
  }

  return { action, done, refused, unchanged, items: outcomes };
}

export async function deleteAllGroupsData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'groups-state/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
